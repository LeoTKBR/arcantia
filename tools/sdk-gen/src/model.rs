//! Representação intermediária (IR) das declarações do dump.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclKind {
    /// `Class`, `BlueprintGeneratedClass`, `AnimBlueprintGeneratedClass`, ...
    Class,
    /// `ScriptStruct`, `UserDefinedStruct`.
    Struct,
}

/// Uma classe ou struct do jogo.
#[derive(Debug, Clone)]
pub struct Decl {
    pub kind: DeclKind,
    /// Rótulo original do dump: `Class`, `BlueprintGeneratedClass`, `ScriptStruct`...
    pub label: String,
    /// Pacote UE, ex.: `Engine`, `Phoenix`, `BP_Biped_Player`.
    pub package: String,
    /// Nome UE sem prefixo, ex.: `Actor`, `Biped_Player`, `Vector`.
    pub name: String,
    /// Nome C++ no header, ex.: `AActor`, `ABiped_Player`, `FVector`.
    pub cpp_name: String,
    /// Nome C++ da classe/struct pai, se houver.
    pub parent_cpp: Option<String>,
    pub size: usize,
    pub inherited: usize,
    pub fields: Vec<Field>,
    pub functions: Vec<Function>,
    /// Arquivo de origem (relativo a `sdk/headers`).
    pub file: String,
}

impl Decl {
    /// `Pacote.Nome`, chave única das declarações.
    pub fn full_name(&self) -> String {
        format!("{}.{}", self.package, self.name)
    }

    /// Caminho do objeto em runtime, conhecido apenas para tipos nativos (`/Script/...`).
    pub fn object_path(&self) -> Option<String> {
        matches!(self.label.as_str(), "Class" | "ScriptStruct")
            .then(|| format!("/Script/{}.{}", self.package, self.name))
    }
}

#[derive(Debug, Clone)]
pub struct Field {
    /// Tipo C++ como aparece no header (ex.: `struct TArray<struct UNetConnection*>`).
    pub ty: String,
    pub name: String,
    pub offset: usize,
    pub size: usize,
    /// Tamanho do array C (`float X[0x3]` → 3).
    pub array_len: Option<usize>,
    /// Bitfield: (bit inicial, largura).
    pub bits: Option<(u8, u8)>,
    /// Campo de preenchimento (`pad_*`) gerado pelo dumper.
    pub is_pad: bool,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    /// Ex.: `Function Engine.Actor.K2_GetActorLocation` (formato usado na busca em runtime).
    pub full_name: String,
    /// Assinatura C++ do header (retorno + parâmetros).
    pub signature: String,
    pub flags: String,
    pub is_delegate: bool,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub label: String,
    pub package: String,
    pub name: String,
    /// `uint8` ou `int32`.
    pub underlying: String,
    pub variants: Vec<(String, i64)>,
    pub file: String,
}

impl EnumDecl {
    pub fn full_name(&self) -> String {
        format!("{}.{}", self.package, self.name)
    }
}

/// Todas as declarações de todos os headers.
#[derive(Debug, Default)]
pub struct Sdk {
    /// Chave: `Pacote.Nome`.
    pub decls: BTreeMap<String, Decl>,
    pub enums: BTreeMap<String, EnumDecl>,
    /// Nome C++ → `Pacote.Nome` (o primeiro visto, em ordem de arquivo).
    pub by_cpp: BTreeMap<String, String>,
    /// Linhas que o parser não reconheceu (exibidas como aviso; não interrompem a geração).
    pub warnings: Vec<String>,
}

impl Sdk {
    pub fn parent(&self, decl: &Decl) -> Option<&Decl> {
        let parent = decl.parent_cpp.as_ref()?;
        self.decls.get(self.by_cpp.get(parent)?)
    }

    /// Cadeia de herança da raiz até `decl` (inclusive).
    pub fn chain<'a>(&'a self, decl: &'a Decl) -> Vec<&'a Decl> {
        let mut chain = vec![decl];
        let mut current = decl;
        while let Some(parent) = self.parent(current) {
            if chain.len() > 64 {
                break; // proteção contra ciclos em dumps corrompidos
            }
            chain.push(parent);
            current = parent;
        }
        chain.reverse();
        chain
    }

    /// Busca por `Pacote.Nome`, nome UE ou nome C++ (sem diferenciar maiúsculas).
    pub fn find(&self, query: &str) -> Vec<&Decl> {
        if let Some(d) = self.decls.get(query) {
            return vec![d];
        }
        let q = query.to_ascii_lowercase();
        self.decls
            .values()
            .filter(|d| {
                d.name.to_ascii_lowercase() == q
                    || d.cpp_name.to_ascii_lowercase() == q
                    || d.full_name().to_ascii_lowercase() == q
            })
            .collect()
    }
}
