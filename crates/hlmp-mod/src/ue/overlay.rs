//! Camada gráfica do HUD do HLMP: desenha o [`HudFrame`] no **canvas do próprio jogo**.
//!
//! Avaliação (ver `docs/mod-runtime.md`): um overlay DX12 (hook de `Present` +
//! `ExecuteCommandLists` com uma crate como `hudhook`) exige criar uma swapchain falsa para
//! achar a vtable, colocar outro MinHook (conflito de símbolos com o `minhook` que já usamos)
//! e mexer no pipeline de renderização — alto risco de derrubar o jogo e impossível de
//! validar sem o jogo instalado. Em vez disso usamos o caminho da própria engine:
//!
//! - `AHUD::DrawHUD` chama o evento `Function Engine.HUD.ReceiveDrawHUD(SizeX, SizeY)` por
//!   ProcessEvent a cada quadro (conferido no dump: `sdk/headers/Engine_classes.h`);
//! - um observador **pós**-ProcessEvent dessa função roda na game thread, com o canvas válido,
//!   e chama `HUD.DrawRect`, `HUD.DrawText` (fonte Roboto da engine) e `HUD.Project`
//!   (nomes sobre a cabeça) — tudo por reflexão, com parâmetros resolvidos por nome.
//!
//! Nada aqui contorna proteção alguma: são as mesmas funções que um Blueprint de HUD usa.
//! O runtime publica um quadro por tick ([`publish`]); o observador desenha o mais recente.

use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context, Result};
use hlmp_sdk::engine::hud;
use hlmp_sdk::types::{FLinearColor, FVector};

use super::call::{CallFrame, UeString};
use super::{Engine, ObjectPtr, hooks};
use crate::hud::draw::{DrawCmd, HudFrame, Rgba, text_scale, to_screen};

/// Limite de comandos desenhados por quadro (custo na game thread).
const MAX_COMMANDS: usize = 400;
/// Fontes da engine, na ordem de preferência. Sem fonte o jogo não desenha nada (a fonte nula,
/// que deveria significar "a padrão", não funciona nesta versão).
const FONTS: [&str; 2] = [
    "Font Roboto.Roboto",
    "Font RobotoDistanceField.RobotoDistanceField",
];
/// Largura aproximada de um caractere da fonte padrão com escala 1 (px), para centralizar.
const CHAR_WIDTH: f32 = 7.5;

struct Overlay {
    engine: Arc<Engine>,
    size_x: usize,
    size_y: usize,
    draw_text: CallFrame,
    draw_rect: CallFrame,
    project: CallFrame,
    font: ObjectPtr,
}

static OVERLAY: OnceLock<Overlay> = OnceLock::new();
static FRAME: Mutex<Option<Arc<HudFrame>>> = Mutex::new(None);

/// Passa a observar `HUD.ReceiveDrawHUD`. Chame fora da game thread (lê a reflexão).
pub fn install(engine: Arc<Engine>) -> Result<()> {
    if OVERLAY.get().is_some() {
        return Ok(());
    }
    let receive = engine.frame(&hud::functions::RECEIVE_DRAW_HUD)?;
    let font = FONTS
        .iter()
        .find_map(|f| engine.find_object(f))
        .context("fonte da engine não encontrada")?;
    let overlay = Overlay {
        font,
        size_x: receive.offset_of("SizeX")?,
        size_y: receive.offset_of("SizeY")?,
        draw_text: engine.frame(&hud::functions::DRAW_TEXT)?,
        draw_rect: engine.frame(&hud::functions::DRAW_RECT)?,
        project: engine.frame(&hud::functions::PROJECT)?,
        engine,
    };
    let function = receive.function;
    overlay.engine.ensure_actor_hook();
    let _ = OVERLAY.set(overlay);
    hooks::watch(function, on_draw_hud, hooks::Phase::Post).context("observar HUD.ReceiveDrawHUD")
}

/// Publica o quadro a desenhar (substitui o anterior).
pub fn publish(frame: HudFrame) {
    if let Ok(mut slot) = FRAME.lock() {
        *slot = Some(Arc::new(frame));
    }
}

fn color(c: Rgba) -> FLinearColor {
    FLinearColor {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

/// Observador pós-`ReceiveDrawHUD` (game thread, canvas válido).
fn on_draw_hud(hud_actor: usize, params: usize) {
    let Some(o) = OVERLAY.get() else {
        return;
    };
    // `try_lock`: nunca bloquear a game thread esperando o runtime.
    let Some(frame) = FRAME.try_lock().ok().and_then(|f| f.clone()) else {
        return;
    };
    let width = super::memory::read_checked::<i32>(params + o.size_x).unwrap_or(0) as f32;
    let height = super::memory::read_checked::<i32>(params + o.size_y).unwrap_or(0) as f32;
    if width < 1.0 || height < 1.0 {
        return;
    }
    for cmd in frame.commands.iter().take(MAX_COMMANDS) {
        let result = match cmd {
            DrawCmd::Rect {
                x,
                y,
                w,
                h,
                color: c,
            } => {
                let (sx, sy) = to_screen(*x, *y, width, height);
                let (sw, sh) = to_screen(*w, *h, width, height);
                draw_rect(o, hud_actor, sx, sy, sw, sh, *c)
            }
            DrawCmd::Text {
                x,
                y,
                text,
                color: c,
                scale,
            } => {
                let (sx, sy) = to_screen(*x, *y, width, height);
                draw_text(o, hud_actor, text, sx, sy, text_scale(*scale, height), *c)
            }
            DrawCmd::WorldText {
                world,
                text,
                color: c,
                scale,
            } => project(o, hud_actor, *world).and_then(|screen| {
                // Z = 0: atrás da câmera (UCanvas::Project).
                let Some((sx, sy)) = screen else {
                    return Ok(());
                };
                let s = text_scale(*scale, height);
                let half = text.chars().count() as f32 * CHAR_WIDTH * s / 2.0;
                draw_text(o, hud_actor, text, sx - half, sy, s, *c)
            }),
        };
        if let Err(e) = result {
            // Um erro aqui significa reflexão inesperada: parar de desenhar neste quadro.
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| tracing::warn!("HUD não desenhado: {e:#}"));
            return;
        }
    }
}

fn draw_rect(o: &Overlay, hud_actor: usize, x: f32, y: f32, w: f32, h: f32, c: Rgba) -> Result<()> {
    let mut f = o.draw_rect.clone();
    f.set("RectColor", color(c))?;
    f.set("ScreenX", x)?;
    f.set("ScreenY", y)?;
    f.set("ScreenW", w)?;
    f.set("ScreenH", h)?;
    // SAFETY: game thread (observador do ProcessEvent); `hud_actor` é o AHUD que está desenhando.
    unsafe { o.engine.invoke(hud_actor, &mut f) };
    Ok(())
}

fn draw_text(
    o: &Overlay,
    hud_actor: usize,
    text: &str,
    x: f32,
    y: f32,
    scale: f32,
    c: Rgba,
) -> Result<()> {
    let s = UeString::new(text);
    let mut f = o.draw_text.clone();
    f.set("Text", s.as_fstring())?;
    f.set("TextColor", color(c))?;
    f.set("ScreenX", x)?;
    f.set("ScreenY", y)?;
    f.set("Font", o.font)?;
    f.set("Scale", scale)?;
    f.set_bool("bScalePosition", false)?;
    // SAFETY: game thread; `s` vive até o fim da chamada (o jogo copia o FString).
    unsafe { o.engine.invoke(hud_actor, &mut f) };
    Ok(())
}

/// Ponto do mundo → tela, ou `None` se estiver atrás da câmera.
fn project(
    o: &Overlay,
    hud_actor: usize,
    world: hlmp_protocol::Vec3,
) -> Result<Option<(f32, f32)>> {
    let mut f = o.project.clone();
    f.set(
        "Location",
        FVector {
            x: world.x,
            y: world.y,
            z: world.z,
        },
    )?;
    // SAFETY: game thread; o canvas do HUD é válido durante o ReceiveDrawHUD.
    unsafe { o.engine.invoke(hud_actor, &mut f) };
    let v: FVector = f.get("ReturnValue")?;
    Ok((v.z > 0.0).then_some((v.x, v.y)))
}
