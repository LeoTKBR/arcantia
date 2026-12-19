@echo off
rem ===========================================================================
rem  ARCANTIA - build completo (release) + pacotes separados em builds\
rem
rem  Uso:
rem    build.bat                compila tudo em release e monta builds\
rem    build.bat --check        antes, roda fmt --check, sdk-check, clippy e testes
rem    build.bat --no-zip       não gera os .zip
rem    build.bat --no-mysql     não baixa nem empacota o MySQL (o dono usará
rem                             database.mode = "external" ou database.mysql_dir)
rem    build.bat --mysql-only   só prepara o MySQL no cache (baixa, confere,
rem                             extrai e enxuga); não precisa do Rust
rem    build.bat --no-build     não compila: empacota os binários já existentes
rem                             em builds\target\release (ou CARGO_TARGET_DIR\release)
rem    build.bat --mysql-cache <pasta>   cache do MySQL (padrão: builds\cache\mysql)
rem    build.bat --out <pasta>           pasta de saída (padrão: builds)
rem    build.bat --help
rem
rem  Saída (builds\):
rem    launcher\   arcantia-launcher.exe + arcantia_mod.dll + LEIA-ME.txt + licenças/termos   (jogadores)
rem    server\     arcantia-host.exe (painel) + arcantia-server.exe (console)
rem                + server.toml + content\ + mapa\ + mysql\ + scripts + LEIA-ME.txt
rem                + LICENSE-MIT, LICENSE-APACHE, TERMOS-DE-USO.md, AVISO-LEGAL.md (dono)
rem                -> data\, mods\, server.toml, content\ e mapa\ já existentes são PRESERVADOS
rem                   (o dono pode rodar o servidor direto daqui e recompilar)
rem    target\release\  arcantia-bot.exe, arcantia-sdk-gen.exe e simbolos (desenvolvimento)
rem    arcantia-launcher-<versão>-windows.zip / arcantia-server-<versão>-windows.zip
rem                (pacotes limpos, sem dados, prontos para distribuir)
rem
rem  MySQL Community Server: baixado uma vez para builds\cache\mysql (fora do git),
rem  conferido por SHA-256 e reduzido ao necessário. Variáveis opcionais:
rem    ARCANTIA_MYSQL_ZIP=C:\caminho\mysql-8.4.11-winx64.zip   zip já baixado
rem    ARCANTIA_MYSQL_CACHE=C:\pasta                          outro cache
rem    ARCANTIA_MYSQL_MIRROR=https://...   baixa <espelho>/mysql-8.4.11-winx64.zip
rem    ARCANTIA_MIN_FREE_MB=N     espaço livre exigido antes de baixar/extrair
rem                           (padrão: 1800 para baixar, 1400 para extrair)
rem ===========================================================================
setlocal EnableExtensions
chcp 65001 >nul
rem %~dp0 muda depois de "shift" (o %0 também é deslocado): guarde a raiz já.
set "ROOT=%~dp0"

set "RUN_CHECKS=0"
set "MAKE_ZIP=0"
set "WITH_MYSQL=1"
set "MYSQL_ONLY=0"
set "DO_BUILD=1"
set "BUILD_TOOLS=0"
set "BUILDS=%ROOT%builds"
if defined ARCANTIA_MYSQL_CACHE (set "MYSQL_CACHE=%ARCANTIA_MYSQL_CACHE%") else (set "MYSQL_CACHE=%ROOT%builds\cache\mysql")

:parse_args
if "%~1"=="" goto :args_done
if /i "%~1"=="--check"       (set "RUN_CHECKS=1" & shift & goto :parse_args)
if /i "%~1"=="--zip"         (set "MAKE_ZIP=1"   & shift & goto :parse_args)
if /i "%~1"=="--no-zip"      (set "MAKE_ZIP=0"   & shift & goto :parse_args)
if /i "%~1"=="--no-mysql"    (set "WITH_MYSQL=0" & shift & goto :parse_args)
if /i "%~1"=="--mysql-only"  (set "MYSQL_ONLY=1" & shift & goto :parse_args)
if /i "%~1"=="--tools"      (set "BUILD_TOOLS=1" & shift & goto :parse_args)
if /i "%~1"=="--no-build"    (set "DO_BUILD=0"   & shift & goto :parse_args)
if /i "%~1"=="--mysql-cache" goto :arg_mysql_cache
if /i "%~1"=="--out"         goto :arg_out
if /i "%~1"=="--help"        goto :usage
if /i "%~1"=="-h"            goto :usage
echo [ERRO] Opção desconhecida: %~1
goto :usage_error
:arg_mysql_cache
if "%~2"=="" (
    echo [ERRO] --mysql-cache precisa de uma pasta.
    goto :usage_error
)
set "MYSQL_CACHE=%~f2"
shift & shift & goto :parse_args
:arg_out
if "%~2"=="" (
    echo [ERRO] --out precisa de uma pasta.
    goto :usage_error
)
set "BUILDS=%~f2"
shift & shift & goto :parse_args
:args_done
rem Caminhos relativos de --out/--mysql-cache já foram resolvidos acima.
cd /d "%ROOT%"
for %%d in ("%MYSQL_CACHE%") do set "MYSQL_CACHE=%%~fd"
if "%MYSQL_ONLY%"=="1" if "%WITH_MYSQL%"=="0" (
    echo [ERRO] --mysql-only e --no-mysql não combinam.
    goto :usage_error
)

set "MYSQL_VERSION=8.4.11"
set "MYSQL_NAME=mysql-%MYSQL_VERSION%-winx64"
rem SHA-256 de mysql-8.4.11-winx64.zip. Calculado de um arquivo cujo MD5 confere com o
rem publicado pela Oracle (2e833921898a9a030ea6bfe81bd811bc, downloads.mysql.com/archives).
rem Ao trocar MYSQL_VERSION, atualize este valor do mesmo jeito (veja docs/development.md).
set "MYSQL_SHA256=a492371d687d2bab088b0062581144a0044b8964baefdf4faa579292b423d25c"
set "MYSQL_RUNTIME=%MYSQL_CACHE%\runtime"
set "PS=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
set "TAR=%SystemRoot%\System32\tar.exe"
set "STAGE=%BUILDS%\.pacote"
set "TMPF=%TEMP%\arcantia-build-%RANDOM%%RANDOM%.txt"

if "%MYSQL_ONLY%"=="1" goto :mysql_only

rem --- Pré-requisitos --------------------------------------------------------
where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERRO] cargo não encontrado. Instale o Rust em https://rustup.rs ^(toolchain MSVC^)
    echo        e abra um novo terminal. Para só preparar o MySQL: build.bat --mysql-only
    goto :fail
)
rustc -vV >nul 2>&1
if errorlevel 1 (
    echo [ERRO] cargo existe, mas o rustc não roda. Rode "rustup default stable" e tente de novo.
    goto :fail
)
rustc -vV | findstr /c:"host: x86_64-pc-windows-msvc" >nul
if errorlevel 1 echo [AVISO] O Rust ativo não é x86_64-pc-windows-msvc. Use: rustup default stable-x86_64-pc-windows-msvc
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" echo [AVISO] Visual Studio / Build Tools não detectado. Instale "Desenvolvimento para desktop com C++" se o link falhar.

rem pkgid: "path+file:///.../arcantia-server#0.1.0" ou "...#arcantia-server@0.1.0"
for /f "tokens=2 delims=#" %%v in ('cargo pkgid -p arcantia-server 2^>nul') do set "VERSION=%%v"
if not defined VERSION set "VERSION=dev"
set "VERSION=%VERSION:*@=%"

if defined CARGO_TARGET_DIR (set "TARGET=%CARGO_TARGET_DIR%") else (set "TARGET=%ROOT%builds\target")
set "RELEASE=%TARGET%\release"

echo.
echo ============================================================
echo   ARCANTIA %VERSION% - build completo
echo ============================================================
cargo --version

rem --- Verificações opcionais (as mesmas do CI) -----------------------------
if "%RUN_CHECKS%"=="0" goto :build
echo.
echo ^>^> [1/4] Formatação: cargo fmt --check
cargo fmt --all --check || goto :fail
echo.
echo ^>^> [2/4] SDK gerado atualizado: cargo sdk-check
cargo sdk-check || goto :fail
echo.
echo ^>^> [3/4] Clippy -D warnings
cargo clippy --workspace --all-targets -- -D warnings || goto :fail
echo.
echo ^>^> [4/4] Testes: cargo test --workspace
cargo test --workspace || goto :fail

rem --- Compilação ------------------------------------------------------------
:build
if "%DO_BUILD%"=="0" (
    echo.
    echo ^>^> --no-build: usando os binários de %RELEASE%
    goto :mysql
)
echo.
echo ^>^> Compilando os componentes selecionados em release
set "PACKAGES=-p arcantia-host -p arcantia-server -p arcantia-mod -p arcantia-launcher"
cargo build --release %PACKAGES% || goto :fail
rem Keep tool-only dependency features out of the distributed binaries.
if "%BUILD_TOOLS%"=="1" (cargo build --release -p arcantia-bot -p arcantia-sdk-gen || goto :fail)

rem --- MySQL (cache) ---------------------------------------------------------
:mysql
if "%WITH_MYSQL%"=="0" goto :package
echo.
echo ^>^> MySQL %MYSQL_VERSION% para o servidor
call :ensure_mysql || goto :fail

rem --- Pacotes (montados limpos em builds\.pacote) ---------------------------
:package
echo.
echo ^>^> Montando os pacotes
if exist "%STAGE%" rmdir /s /q "%STAGE%"
mkdir "%STAGE%\launcher" "%STAGE%\server\modelos"  || goto :fail

rem Launcher (jogadores)
call :copy "%RELEASE%\arcantia-launcher.exe" "%STAGE%\launcher" || goto :fail
call :copy "%RELEASE%\arcantia_mod.dll"      "%STAGE%\launcher" || goto :fail
call :fill "%ROOT%packaging\launcher\LEIA-ME.txt" "%STAGE%\launcher\LEIA-ME.txt" || goto :fail

rem Servidor (dono)
call :copy "%RELEASE%\arcantia-host.exe"   "%STAGE%\server" || goto :fail
call :copy "%RELEASE%\arcantia-server.exe" "%STAGE%\server" || goto :fail
call :copy "%ROOT%packaging\server\iniciar-servidor-console.bat" "%STAGE%\server" || goto :fail
call :copy "%ROOT%packaging\server\liberar-firewall.bat"         "%STAGE%\server" || goto :fail
call :fill "%ROOT%packaging\server\LEIA-ME.txt" "%STAGE%\server\LEIA-ME.txt" || goto :fail
rem Licenças, termos de uso e aviso legal do projeto: arquivos do projeto (não do dono), sempre os
rem desta versão, no topo dos dois pacotes.
for %%f in (AVISO-LEGAL.md TERMOS-DE-USO.md LICENSE-MIT LICENSE-APACHE) do (
    call :copy "%ROOT%%%f" "%STAGE%\launcher" || goto :fail
    call :copy "%ROOT%%%f" "%STAGE%\server" || goto :fail
)
copy /y "%ROOT%config\server.example.toml" "%STAGE%\server\server.toml" >nul || goto :fail
copy /y "%ROOT%config\server.example.toml" "%STAGE%\server\modelos\server.toml" >nul || goto :fail
call :mirror "%ROOT%config\content" "%STAGE%\server\content" || goto :fail
call :mirror "%ROOT%config\content" "%STAGE%\server\modelos\content" || goto :fail
call :mirror "%ROOT%config\mapa" "%STAGE%\server\mapa" || goto :fail
call :mirror "%ROOT%config\mapa" "%STAGE%\server\modelos\mapa" || goto :fail
rem Só como modelo: a pasta mods\ é do dono e nunca é criada nem alterada aqui.
call :mirror "%ROOT%config\mods" "%STAGE%\server\modelos\mods" || goto :fail
if "%WITH_MYSQL%"=="1" call :mirror "%MYSQL_RUNTIME%" "%STAGE%\server\mysql" || goto :fail
if exist "%STAGE%\server\mysql\arcantia-mysql-version.txt" del /q "%STAGE%\server\mysql\arcantia-mysql-version.txt"

rem Ferramentas e simbolos ficam somente em builds\target\release.

rem --- Zips (dos pacotes limpos) --------------------------------------------
if "%MAKE_ZIP%"=="0" goto :install
echo ^>^> Compactando
call :zip "%STAGE%\launcher" "%BUILDS%\arcantia-launcher-%VERSION%-windows.zip" || goto :fail
call :zip "%STAGE%\server"   "%BUILDS%\arcantia-server-%VERSION%-windows.zip"   || goto :fail

rem --- Atualiza builds\ preservando os dados do dono --------------------------
:install
echo ^>^> Atualizando %BUILDS%
call :mirror "%STAGE%\launcher" "%BUILDS%\launcher" || goto :fail
if "%WITH_MYSQL%"=="0" goto :install_server
call :mirror "%STAGE%\server\mysql" "%BUILDS%\server\mysql"
if errorlevel 1 (
    echo [ERRO] Não foi possível atualizar builds\server\mysql. O servidor está aberto? Feche-o e rode de novo.
    goto :fail
)
:install_server
rem Nunca use /MIR aqui: apagaria data\ (banco, chaves, certificado) do dono.
call :mirror "%STAGE%\server\modelos" "%BUILDS%\server\modelos" || goto :fail
set "KEEP="
if exist "%BUILDS%\server\server.toml" (
    set "KEEP=/XF server.toml"
    echo    server.toml existente mantido ^(modelo novo em server\modelos^)
)
set "KEEP_DIR=/XD "%STAGE%\server\mysql" "%STAGE%\server\modelos""
if exist "%BUILDS%\server\content" (
    set "KEEP_DIR=%KEEP_DIR% "%STAGE%\server\content""
    echo    content\ existente mantido ^(exemplos novos em server\modelos\content^)
)
rem O mapa é do dono (o editor do painel grava mapa\mundo.toml): só é criado se não existir.
if exist "%BUILDS%\server\mapa" (
    set "KEEP_DIR=%KEEP_DIR% "%STAGE%\server\mapa""
    echo    mapa\ existente mantido ^(exemplo novo em server\modelos\mapa^)
)
robocopy "%STAGE%\server" "%BUILDS%\server" /E %KEEP% %KEEP_DIR% /R:2 /W:1 /NFL /NDL /NJH /NJS /NP >nul
if errorlevel 8 (
    echo [ERRO] Falha ao copiar para builds\server. O servidor está aberto? Feche-o e rode de novo.
    goto :fail
)
rmdir /s /q "%STAGE%"

echo.
echo ============================================================
echo   Build concluído com sucesso - ARCANTIA %VERSION%
echo ============================================================
echo   Jogadores:  %BUILDS%\launcher
echo   Servidor:   %BUILDS%\server   ^(abra arcantia-host.exe; ajuste server.toml^)
echo   Ferramentas e simbolos: %RELEASE%
if "%MAKE_ZIP%"=="1" (
    echo   Zips:
    echo     %BUILDS%\arcantia-launcher-%VERSION%-windows.zip
    echo     %BUILDS%\arcantia-server-%VERSION%-windows.zip
)
if "%WITH_MYSQL%"=="0" echo   [AVISO] Sem MySQL no pacote ^(--no-mysql^).
echo.
if "%RUN_CHECKS%"=="0" echo Dica: use "build.bat --check" para rodar também fmt, clippy e testes.
call :cleanup
endlocal & exit /b 0

rem --- Só o MySQL ------------------------------------------------------------
:mysql_only
echo.
echo ^>^> MySQL %MYSQL_VERSION% ^(--mysql-only^), cache: %MYSQL_CACHE%
call :ensure_mysql || goto :fail
call :cleanup
echo.
echo MySQL pronto em %MYSQL_RUNTIME%
endlocal & exit /b 0

rem ===========================================================================
rem  :copy <arquivo> <pasta>  - copia e falha se o arquivo não existir
:copy
if not exist "%~1" (
    echo [ERRO] Arquivo não encontrado: %~1
    if "%DO_BUILD%"=="0" echo        ^(--no-build: compile antes com "cargo build --release --workspace"^)
    exit /b 1
)
copy /y "%~1" "%~2" >nul
exit /b %errorlevel%

rem  :mirror <origem> <destino>  - espelha uma pasta (robocopy: código ^>= 8 é erro)
:mirror
if not exist "%~1" (
    echo [ERRO] Pasta não encontrada: %~1
    exit /b 1
)
robocopy "%~1" "%~2" /MIR /R:2 /W:1 /NFL /NDL /NJH /NJS /NP >nul
if errorlevel 8 exit /b 1
exit /b 0

rem  :fill <modelo> <destino>  - copia trocando @VERSION@ pela versão
:fill
if not exist "%~1" (
    echo [ERRO] Modelo não encontrado: %~1
    exit /b 1
)
"%PS%" -NoProfile -ExecutionPolicy Bypass -Command "$t = [IO.File]::ReadAllText('%~1'); [IO.File]::WriteAllText('%~2', $t.Replace('@VERSION@', '%VERSION%'), (New-Object Text.UTF8Encoding $true))" 2>nul
if errorlevel 1 copy /y "%~1" "%~2" >nul
exit /b 0

rem  :zip <pasta> <arquivo.zip>  - compacta o conteúdo da pasta
:zip
if exist "%~2" del /q "%~2"
if exist "%TAR%" (
    "%TAR%" -a -c -f "%~2" -C "%~1" * || exit /b 1
    exit /b 0
)
if exist "%PS%" (
    "%PS%" -NoProfile -ExecutionPolicy Bypass -Command "Compress-Archive -Path '%~1\*' -DestinationPath '%~2' -Force" || exit /b 1
    exit /b 0
)
echo [AVISO] tar e PowerShell não encontrados: %~nx2 não gerado.
exit /b 0

rem  :download <url> <arquivo>  - baixa para <arquivo>.part e renomeia no fim
:download
if exist "%~2.part" del /q "%~2.part"
where curl.exe >nul 2>&1
if errorlevel 1 goto :download_ps
curl.exe -fL --retry 3 --connect-timeout 20 --progress-bar -o "%~2.part" "%~1"
if errorlevel 1 goto :download_ps
move /y "%~2.part" "%~2" >nul
exit /b 0
:download_ps
if exist "%~2.part" del /q "%~2.part"
"%PS%" -NoProfile -ExecutionPolicy Bypass -Command "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -TimeoutSec 60 -Uri '%~1' -OutFile '%~2.part'"
if errorlevel 1 (
    if exist "%~2.part" del /q "%~2.part"
    exit /b 1
)
move /y "%~2.part" "%~2" >nul
exit /b 0

rem  :sha256 <arquivo>  - define FILE_SHA256 (minúsculas; vazio se falhar)
:sha256
set "FILE_SHA256="
set "ARCANTIA_HASH_FILE=%~1"
"%PS%" -NoProfile -ExecutionPolicy Bypass -Command "(Get-FileHash -Algorithm SHA256 -LiteralPath $env:ARCANTIA_HASH_FILE).Hash.ToLowerInvariant()" > "%TMPF%" 2>nul
if exist "%TMPF%" set /p FILE_SHA256=<"%TMPF%"
if exist "%TMPF%" del /q "%TMPF%"
set "ARCANTIA_HASH_FILE="
exit /b 0

rem  :check_free <pasta> <MB>  - falha se o disco da pasta tiver menos de <MB> livres
:check_free
set "NEED_MB=%~2"
if defined ARCANTIA_MIN_FREE_MB set "NEED_MB=%ARCANTIA_MIN_FREE_MB%"
set "FREE_MB="
set "ARCANTIA_FREE_DIR=%~1"
"%PS%" -NoProfile -ExecutionPolicy Bypass -Command "$r = [IO.Path]::GetPathRoot([IO.Path]::GetFullPath($env:ARCANTIA_FREE_DIR)); [math]::Floor((New-Object IO.DriveInfo $r).AvailableFreeSpace / 1MB)" > "%TMPF%" 2>nul
if exist "%TMPF%" set /p FREE_MB=<"%TMPF%"
if exist "%TMPF%" del /q "%TMPF%"
set "ARCANTIA_FREE_DIR="
if defined FREE_MB goto :check_free_cmp
echo [AVISO] Não foi possível medir o espaço livre em %~1; seguindo assim mesmo.
exit /b 0
:check_free_cmp
if %FREE_MB% GEQ %NEED_MB% exit /b 0
echo [ERRO] Espaço insuficiente no disco de %~1: %FREE_MB% MB livres, são necessários %NEED_MB% MB.
echo        Libere espaço ou use outra pasta: build.bat --mysql-cache D:\outra\pasta
exit /b 1

rem  :cleanup  - remove arquivos temporários
:cleanup
if exist "%TMPF%" del /q "%TMPF%"
exit /b 0

rem  :ensure_mysql  - deixa o MySQL enxuto em <cache>\runtime
:ensure_mysql
set "CACHED="
if exist "%MYSQL_RUNTIME%\arcantia-mysql-version.txt" set /p CACHED=<"%MYSQL_RUNTIME%\arcantia-mysql-version.txt"
if not exist "%MYSQL_RUNTIME%\bin\mysqld.exe" set "CACHED="
if "%CACHED%"=="%MYSQL_VERSION%" (
    echo    Em cache: %MYSQL_RUNTIME%
    exit /b 0
)
if not exist "%MYSQL_CACHE%" mkdir "%MYSQL_CACHE%"
if not exist "%MYSQL_CACHE%" (
    echo [ERRO] Não foi possível criar %MYSQL_CACHE%.
    exit /b 1
)
set "MYSQL_SRC=%MYSQL_CACHE%\%MYSQL_NAME%"
rem Só existe se uma extração anterior terminou (extraímos numa pasta temporária).
if exist "%MYSQL_SRC%\bin\mysqld.exe" goto :mysql_slim
set "MYSQL_ZIP=%MYSQL_CACHE%\%MYSQL_NAME%.zip"
set "ZIP_IS_OURS=1"
if defined ARCANTIA_MYSQL_ZIP (
    set "MYSQL_ZIP=%ARCANTIA_MYSQL_ZIP%"
    set "ZIP_IS_OURS=0"
)
if exist "%MYSQL_ZIP%" goto :mysql_verify
if "%ZIP_IS_OURS%"=="0" (
    echo [ERRO] ARCANTIA_MYSQL_ZIP aponta para um arquivo que não existe: %MYSQL_ZIP%
    exit /b 1
)
call :check_free "%MYSQL_CACHE%" 1800 || exit /b 1
echo    Baixando %MYSQL_NAME%.zip ^(cerca de 270 MB, só na primeira vez^)...
if defined ARCANTIA_MYSQL_MIRROR goto :mysql_mirror
call :download "https://cdn.mysql.com/Downloads/MySQL-8.4/%MYSQL_NAME%.zip" "%MYSQL_ZIP%" && goto :mysql_verify
call :download "https://cdn.mysql.com/archives/mysql-8.4/%MYSQL_NAME%.zip" "%MYSQL_ZIP%" && goto :mysql_verify
goto :mysql_download_failed
:mysql_mirror
rem Espelho próprio (rede interna, CI): o SHA-256 garante que é o mesmo arquivo.
call :download "%ARCANTIA_MYSQL_MIRROR%/%MYSQL_NAME%.zip" "%MYSQL_ZIP%" && goto :mysql_verify
:mysql_download_failed
echo [ERRO] Não foi possível baixar o MySQL %MYSQL_VERSION%.
echo        Verifique a conexão com a internet, proxy/antivírus e o espaço livre em disco.
echo        Ou baixe "Windows (x86, 64-bit), ZIP Archive" %MYSQL_VERSION% em
echo        https://downloads.mysql.com/archives/community/ e rode:
echo          set ARCANTIA_MYSQL_ZIP=C:\caminho\%MYSQL_NAME%.zip
echo          build.bat
echo        Ou gere sem MySQL: build.bat --no-mysql
exit /b 1

:mysql_verify
echo    Conferindo SHA-256 de %MYSQL_ZIP%...
call :sha256 "%MYSQL_ZIP%"
if not defined FILE_SHA256 (
    echo [ERRO] Não foi possível calcular o SHA-256 ^(PowerShell indisponível?^).
    exit /b 1
)
if /i "%FILE_SHA256%"=="%MYSQL_SHA256%" goto :mysql_extract
echo [ERRO] O arquivo do MySQL não confere ^(corrompido, incompleto ou de outra versão^).
echo        esperado: %MYSQL_SHA256%
echo        obtido:   %FILE_SHA256%
if "%ZIP_IS_OURS%"=="1" (
    del /q "%MYSQL_ZIP%"
    echo        O arquivo baixado foi apagado. Rode de novo para baixar outra vez.
) else (
    echo        Confira ARCANTIA_MYSQL_ZIP: precisa ser %MYSQL_NAME%.zip oficial.
)
exit /b 1

:mysql_extract
call :check_free "%MYSQL_CACHE%" 1400 || exit /b 1
echo    Extraindo %MYSQL_ZIP%...
set "MYSQL_TMP=%MYSQL_CACHE%\.extraindo"
if exist "%MYSQL_TMP%" rmdir /s /q "%MYSQL_TMP%"
mkdir "%MYSQL_TMP%" || exit /b 1
if exist "%TAR%" (
    "%TAR%" -x -f "%MYSQL_ZIP%" -C "%MYSQL_TMP%"
) else (
    "%PS%" -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -Path '%MYSQL_ZIP%' -DestinationPath '%MYSQL_TMP%' -Force"
)
if errorlevel 1 goto :mysql_extract_failed
if not exist "%MYSQL_TMP%\%MYSQL_NAME%\bin\mysqld.exe" goto :mysql_extract_failed
if exist "%MYSQL_SRC%" rmdir /s /q "%MYSQL_SRC%"
move "%MYSQL_TMP%\%MYSQL_NAME%" "%MYSQL_SRC%" >nul || goto :mysql_extract_failed
rmdir /s /q "%MYSQL_TMP%"
goto :mysql_slim
:mysql_extract_failed
if exist "%MYSQL_TMP%" rmdir /s /q "%MYSQL_TMP%"
echo [ERRO] Falha ao extrair %MYSQL_ZIP% ^(disco cheio? antivírus bloqueando?^).
echo        Esperado: %MYSQL_NAME%\bin\mysqld.exe dentro do zip.
exit /b 1

:mysql_slim
echo    Reduzindo ao necessário ^(servidor, cliente, mensagens, licença^)...
if exist "%MYSQL_RUNTIME%" rmdir /s /q "%MYSQL_RUNTIME%"
mkdir "%MYSQL_RUNTIME%\bin" || goto :mysql_slim_failed
for %%f in (mysqld mysql mysqladmin mysqldump) do (
    copy /y "%MYSQL_SRC%\bin\%%f.exe" "%MYSQL_RUNTIME%\bin" >nul || goto :mysql_slim_failed
)
copy /y "%MYSQL_SRC%\bin\*.dll" "%MYSQL_RUNTIME%\bin" >nul || goto :mysql_slim_failed
del /q "%MYSQL_RUNTIME%\bin\*-debug.dll" 2>nul
call :mirror "%MYSQL_SRC%\lib\private" "%MYSQL_RUNTIME%\lib\private" || goto :mysql_slim_failed
call :mirror "%MYSQL_SRC%\share" "%MYSQL_RUNTIME%\share" || goto :mysql_slim_failed
copy /y "%MYSQL_SRC%\LICENSE" "%MYSQL_RUNTIME%" >nul || goto :mysql_slim_failed
copy /y "%MYSQL_SRC%\README" "%MYSQL_RUNTIME%" >nul
rem A marca de versão vai por último: sem ela, a próxima execução refaz tudo.
> "%MYSQL_RUNTIME%\arcantia-mysql-version.txt" echo %MYSQL_VERSION%
if exist "%MYSQL_SRC%" rmdir /s /q "%MYSQL_SRC%"
if "%ZIP_IS_OURS%"=="1" if exist "%MYSQL_ZIP%" del /q "%MYSQL_ZIP%"
echo    Pronto: %MYSQL_RUNTIME%
exit /b 0
:mysql_slim_failed
if exist "%MYSQL_RUNTIME%" rmdir /s /q "%MYSQL_RUNTIME%"
echo [ERRO] Falha ao montar %MYSQL_RUNTIME% ^(disco cheio?^).
exit /b 1

:usage
call :usage_text
endlocal & exit /b 0

:usage_error
call :usage_text
endlocal & exit /b 2

:usage_text
echo Uso: build.bat [--check] [--zip] [--no-zip] [--no-mysql] [--mysql-only] [--no-build] [--tools]
echo                [--mysql-cache ^<pasta^>] [--out ^<pasta^>]
echo   --tools        compila tambem arcantia-bot e arcantia-sdk-gen
echo   --check        roda fmt --check, sdk-check, clippy e testes antes de compilar
echo   --zip          gera os arquivos .zip para distribuicao ^(opcional^)
echo   --no-zip       não gera os arquivos .zip
echo   --no-mysql     não baixa nem empacota o MySQL
echo   --mysql-only   só baixa/confere/extrai/enxuga o MySQL no cache ^(sem Rust^)
echo   --no-build     não compila; empacota os binários já existentes em builds\target\release
echo   --mysql-cache  pasta do cache do MySQL ^(padrão builds\cache\mysql; ou ARCANTIA_MYSQL_CACHE^)
echo   --out          pasta de saída ^(padrão builds^)
echo Saída em builds\launcher, builds\server e builds\target ^(zips com --zip^)
exit /b 0

:fail
if exist "%STAGE%" rmdir /s /q "%STAGE%" 2>nul
call :cleanup
echo.
echo ============================================================
echo   BUILD FALHOU - veja as mensagens acima
echo ============================================================
endlocal & exit /b 1
