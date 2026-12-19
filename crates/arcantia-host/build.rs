//! Ícone e metadados do executável no Windows. Sem o SDK do Windows (rc.exe), o build segue
//! sem ícone embutido (a janela continua com o ícone, que vem do código).

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/server-icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/server-icon.ico")
            .set("FileDescription", "ARCANTIA — Painel do Servidor")
            .set("ProductName", "ARCANTIA");
        if let Err(e) = res.compile() {
            println!("cargo:warning=ícone do executável não embutido: {e}");
        }
    }
}
