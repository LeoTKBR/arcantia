@echo off
rem ===========================================================================
rem  ARCANTIA - inicia o servidor sem interface (console), útil em VPS/máquina dedicada.
rem  Para a interface gráfica, abra arcantia-host.exe.
rem  Encerrar: Ctrl+C (salva todos os jogadores antes de desligar).
rem ===========================================================================
setlocal EnableExtensions
chcp 65001 >nul
cd /d "%~dp0"
"%~dp0arcantia-server.exe" --config "%~dp0server.toml" %*
echo.
echo Servidor encerrado (código %errorlevel%).
pause
endlocal
