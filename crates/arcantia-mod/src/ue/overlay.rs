//! Camada gráfica do HUD do ARCANTIA: desenha o [`HudFrame`] no **canvas do próprio jogo**.
//!
//! Avaliação (ver `docs/mod-runtime.md`): um overlay DX12 (hook de `Present` +
//! `ExecuteCommandLists` com uma crate como `hudhook`) exige criar uma swapchain falsa para
//! achar a vtable, colocar outro MinHook (conflito de símbolos com o `minhook` que já usamos)
//! e mexer no pipeline de renderização — alto risco de derrubar o jogo e impossível de
//! validar sem o jogo instalado. Em vez disso usamos o caminho da própria engine:
//!
//! - `AHUD::DrawHUD` chama o evento `Function Engine.HUD.ReceiveDrawHUD(SizeX, SizeY)` por
//!   ProcessEvent a cada quadro (conferido no dump);
//! - um observador **pós**-ProcessEvent dessa função roda na game thread, com o canvas válido,
//!   e chama `HUD.DrawRect`, `HUD.Project` (nomes sobre a cabeça) e, no `UCanvas` do HUD,
//!   `K2_DrawText` (contorno, sombra, centralizar) e `K2_TextSize` (medir para alinhar) — tudo
//!   por reflexão, com parâmetros resolvidos por nome.
//!
//! Fontes: as que a engine já carrega. `Regular` = Roboto; `Bold` = `RobotoDistanceField`
//! (Roboto Black, fonte de campo de distância: grossa e nítida em qualquer tamanho). A altura de
//! cada fonte é medida no primeiro quadro, e cada texto é escalado para o tamanho pedido.
//!
//! Nada aqui contorna proteção alguma: são as mesmas funções que um Blueprint de HUD usa.
//! O runtime publica um quadro por tick ([`publish`]); o observador desenha o mais recente.

use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context, Result};
use arcantia_sdk::engine::{canvas, hud};
use arcantia_sdk::types::{FLinearColor, FVector, FVector2D};

use super::call::{CallFrame, UeString};
use super::memory::read_checked;
use super::{Engine, ObjectPtr, hooks};
use crate::hud::draw::{
    Align, DrawCmd, HudFrame, Rgba, TextStyle, Weight, bold_safe, palette, screen_text_size,
    to_screen,
};

/// Limite de comandos desenhados por quadro (custo na game thread).
const MAX_COMMANDS: usize = 700;
/// Fonte do texto corrido. Sem fonte o jogo não desenha nada (a nula, que deveria significar
/// "a padrão", não funciona nesta versão).
const REGULAR_FONT: &str = "Font Roboto.Roboto";
/// Fonte em negrito (Roboto Black, campo de distância).
const BOLD_FONT: &str = "Font RobotoDistanceField.RobotoDistanceField";
/// Altura de linha (px, escala 1) se a medição falhar.
const FALLBACK_HEIGHT: [f32; 2] = [16.0, 48.0];

struct Overlay {
    engine: Arc<Engine>,
    size_x: usize,
    size_y: usize,
    draw_rect: CallFrame,
    project: CallFrame,
    draw_text: CallFrame,
    text_size: CallFrame,
    /// `[regular, bold]`.
    fonts: [ObjectPtr; 2],
}

static OVERLAY: OnceLock<Overlay> = OnceLock::new();
static FRAME: Mutex<Option<Arc<HudFrame>>> = Mutex::new(None);
/// Altura de linha medida de cada fonte (px com escala 1), `[regular, bold]`.
static LINE_HEIGHT: OnceLock<[f32; 2]> = OnceLock::new();

/// Passa a observar `HUD.ReceiveDrawHUD`. Chame fora da game thread (lê a reflexão).
pub fn install(engine: Arc<Engine>) -> Result<()> {
    if OVERLAY.get().is_some() {
        return Ok(());
    }
    let receive = engine.frame(&hud::functions::RECEIVE_DRAW_HUD)?;
    let regular = engine
        .find_object(REGULAR_FONT)
        .or_else(|| engine.find_object(BOLD_FONT))
        .context("fonte da engine não encontrada")?;
    let bold = engine.find_object(BOLD_FONT).unwrap_or(regular);
    let overlay = Overlay {
        fonts: [regular, bold],
        size_x: receive.offset_of("SizeX")?,
        size_y: receive.offset_of("SizeY")?,
        draw_rect: engine.frame(&hud::functions::DRAW_RECT)?,
        project: engine.frame(&hud::functions::PROJECT)?,
        draw_text: engine.frame(&canvas::functions::K2_DRAW_TEXT)?,
        text_size: engine.frame(&canvas::functions::K2_TEXT_SIZE)?,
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

fn vec2(x: f32, y: f32) -> FVector2D {
    FVector2D { x, y }
}

/// O que é preciso para desenhar neste quadro.
struct Target<'a> {
    o: &'a Overlay,
    hud: ObjectPtr,
    canvas: ObjectPtr,
    width: f32,
    height: f32,
    line_height: [f32; 2],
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
    let width = read_checked::<i32>(params + o.size_x).unwrap_or(0) as f32;
    let height = read_checked::<i32>(params + o.size_y).unwrap_or(0) as f32;
    let canvas = read_checked::<usize>(hud_actor + hud::offsets::CANVAS).unwrap_or(0);
    if width < 1.0 || height < 1.0 || canvas == 0 {
        return;
    }
    let line_height = *LINE_HEIGHT.get_or_init(|| measure_fonts(o, canvas));
    let t = Target {
        o,
        hud: hud_actor,
        canvas,
        width,
        height,
        line_height,
    };
    for cmd in frame.commands.iter().take(MAX_COMMANDS) {
        if let Err(e) = draw(&t, cmd) {
            // Um erro aqui significa reflexão inesperada: parar de desenhar neste quadro.
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| tracing::warn!("HUD não desenhado: {e:#}"));
            return;
        }
    }
}

/// Altura de linha de cada fonte com escala 1 (game thread, canvas válido).
fn measure_fonts(o: &Overlay, canvas: ObjectPtr) -> [f32; 2] {
    let mut out = FALLBACK_HEIGHT;
    for (i, font) in o.fonts.iter().enumerate() {
        match text_size(o, canvas, *font, "Hg", 1.0) {
            Ok(size) if size.y > 1.0 && size.y < 500.0 => out[i] = size.y,
            other => tracing::debug!(?other, "fonte do HUD não medida: altura padrão"),
        }
    }
    tracing::info!(
        regular = out[0],
        bold = out[1],
        "fontes do HUD medidas (px, escala 1)"
    );
    out
}

fn draw(t: &Target<'_>, cmd: &DrawCmd) -> Result<()> {
    match cmd {
        DrawCmd::Rect { x, y, w, h, color } => {
            let (sx, sy) = to_screen(*x, *y, t.width, t.height);
            let (sw, sh) = to_screen(*w, *h, t.width, t.height);
            draw_rect(t, sx, sy, sw, sh, *color)
        }
        DrawCmd::Gradient {
            x,
            y,
            w,
            h,
            top,
            bottom,
        } => {
            let (sx, sy) = to_screen(*x, *y, t.width, t.height);
            let (sw, sh) = to_screen(*w, *h, t.width, t.height);
            // Faixas de ~4 px: o olho não vê os degraus.
            let strips = (sh / 4.0).clamp(1.0, 12.0) as usize;
            let step = sh / strips as f32;
            for i in 0..strips {
                let c = top.lerp(*bottom, (i as f32 + 0.5) / strips as f32);
                // +0,5 px de sobreposição para não abrir frestas entre as faixas.
                draw_rect(t, sx, sy + step * i as f32, sw, step + 0.5, c)?;
            }
            Ok(())
        }
        DrawCmd::Text { x, y, text, style } => {
            let (sx, sy) = to_screen(*x, *y, t.width, t.height);
            draw_text(t, text, sx, sy, style)
        }
        DrawCmd::Spans { x, y, spans } => {
            let (mut sx, sy) = to_screen(*x, *y, t.width, t.height);
            for (text, style) in spans {
                let style = style.align(Align::Left);
                draw_text(t, text, sx, sy, &style)?;
                sx += measure(t, text, &style)?;
            }
            Ok(())
        }
        DrawCmd::WorldText {
            world,
            dy,
            text,
            style,
        } => {
            // Z = 0: atrás da câmera (UCanvas::Project).
            let Some((sx, sy)) = project(t, *world)? else {
                return Ok(());
            };
            let (_, sdy) = to_screen(0.0, *dy, t.width, t.height);
            draw_text(t, text, sx, sy + sdy, style)
        }
        DrawCmd::WorldBar {
            world,
            dy,
            w,
            h,
            fraction,
            fill,
            back,
        } => {
            let Some((cx, cy)) = project(t, *world)? else {
                return Ok(());
            };
            let (sw, sh) = to_screen(*w, *h, t.width, t.height);
            let (_, sdy) = to_screen(0.0, *dy, t.width, t.height);
            let (x, y) = (cx - sw / 2.0, cy + sdy);
            draw_rect(t, x - 1.0, y - 1.0, sw + 2.0, sh + 2.0, palette::OUTLINE)?;
            draw_rect(t, x, y, sw, sh, *back)?;
            if *fraction > 0.0 {
                draw_rect(t, x, y, sw * fraction.clamp(0.0, 1.0), sh, *fill)?;
            }
            Ok(())
        }
    }
}

fn draw_rect(t: &Target<'_>, x: f32, y: f32, w: f32, h: f32, c: Rgba) -> Result<()> {
    if w <= 0.0 || h <= 0.0 || c.a <= 0.0 {
        return Ok(());
    }
    let mut f = t.o.draw_rect.clone();
    f.set("RectColor", color(c))?;
    f.set("ScreenX", x)?;
    f.set("ScreenY", y)?;
    f.set("ScreenW", w)?;
    f.set("ScreenH", h)?;
    // SAFETY: game thread (observador do ProcessEvent); `t.hud` é o AHUD que está desenhando.
    unsafe { t.o.engine.invoke(t.hud, &mut f) };
    Ok(())
}

fn font_index(style: &TextStyle) -> usize {
    match style.weight {
        Weight::Regular => 0,
        Weight::Bold => 1,
    }
}

/// Escala da fonte para chegar ao tamanho pedido na tela real.
fn scale_for(t: &Target<'_>, style: &TextStyle) -> f32 {
    screen_text_size(style.size, t.height) / t.line_height[font_index(style)]
}

/// Largura do texto na tela real.
fn measure(t: &Target<'_>, text: &str, style: &TextStyle) -> Result<f32> {
    let font = t.o.fonts[font_index(style)];
    let text = printable(text, style);
    Ok(text_size(t.o, t.canvas, font, &text, scale_for(t, style))?.x)
}

/// Texto como a fonte do estilo consegue desenhar.
fn printable<'t>(text: &'t str, style: &TextStyle) -> std::borrow::Cow<'t, str> {
    match style.weight {
        Weight::Regular => std::borrow::Cow::Borrowed(text),
        Weight::Bold => bold_safe(text),
    }
}

fn text_size(
    o: &Overlay,
    canvas: ObjectPtr,
    font: ObjectPtr,
    text: &str,
    scale: f32,
) -> Result<FVector2D> {
    let s = UeString::new(text);
    let mut f = o.text_size.clone();
    f.set("RenderFont", font)?;
    f.set("RenderText", s.as_fstring())?;
    f.set("Scale", vec2(scale, scale))?;
    // SAFETY: game thread; canvas do HUD válido durante o ReceiveDrawHUD; `s` vive até o fim.
    unsafe { o.engine.invoke(canvas, &mut f) };
    f.get("ReturnValue")
}

fn draw_text(t: &Target<'_>, text: &str, x: f32, y: f32, style: &TextStyle) -> Result<()> {
    if text.is_empty() || style.color.a <= 0.0 {
        return Ok(());
    }
    let scale = scale_for(t, style);
    let x = match style.align {
        Align::Left | Align::Center => x,
        Align::Right => x - measure(t, text, style)?,
    };
    let px = screen_text_size(style.size, t.height);
    let fade = style.color.a;
    let s = UeString::new(&printable(text, style));
    let mut f = t.o.draw_text.clone();
    f.set("RenderFont", t.o.fonts[font_index(style)])?;
    f.set("RenderText", s.as_fstring())?;
    f.set("ScreenPosition", vec2(x, y))?;
    f.set("Scale", vec2(scale, scale))?;
    f.set("RenderColor", color(style.color))?;
    f.set("Kerning", 0.0f32)?;
    if style.shadow {
        let offset = (px / 14.0).max(1.0);
        f.set(
            "ShadowColor",
            color(palette::SHADOW.with_alpha(palette::SHADOW.a * fade)),
        )?;
        f.set("ShadowOffset", vec2(offset, offset))?;
    }
    f.set_bool("bCentreX", style.align == Align::Center)?;
    f.set_bool("bCentreY", false)?;
    if let Some(outline) = style.outline {
        f.set_bool("bOutlined", true)?;
        f.set("OutlineColor", color(outline.with_alpha(outline.a * fade)))?;
    }
    // SAFETY: game thread; canvas do HUD válido; `s` vive até o fim da chamada (o jogo copia).
    unsafe { t.o.engine.invoke(t.canvas, &mut f) };
    Ok(())
}

/// Ponto do mundo → tela, ou `None` se estiver atrás da câmera.
fn project(t: &Target<'_>, world: arcantia_protocol::Vec3) -> Result<Option<(f32, f32)>> {
    let mut f = t.o.project.clone();
    f.set(
        "Location",
        FVector {
            x: world.x,
            y: world.y,
            z: world.z,
        },
    )?;
    // SAFETY: game thread; o canvas do HUD é válido durante o ReceiveDrawHUD.
    unsafe { t.o.engine.invoke(t.hud, &mut f) };
    let v: FVector = f.get("ReturnValue")?;
    Ok((v.z > 0.0).then_some((v.x, v.y)))
}
