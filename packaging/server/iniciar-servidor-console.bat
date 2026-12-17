@echo off
rem ===========================================================================
rem  HLMP - inicia o servidor sem interface (console), útil em VPS/máquina dedicada.
rem  Para a interface gráfica, abra hlmp-host.exe.
rem  Encerrar: Ctrl+C (salva todos os jogadores antes de desligar).
rem ===========================================================================
setlocal EnableExtensions
chcp 65001 >nul
cd /d "%~dp0"
"%~dp0hlmp-server.exe" --config "%~dp0server.toml" %*
echo.
echo Servidor encerrado (código %errorlevel%).
pause
endlocal
