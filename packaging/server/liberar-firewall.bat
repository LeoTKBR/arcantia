@echo off
rem ===========================================================================
rem  ARCANTIA - libera o servidor no Firewall do Windows (precisa de administrador)
rem
rem  Uso:  liberar-firewall.bat [porta_do_jogo] [porta_de_contas]
rem        padrão: 7777 (UDP e TCP)  e  7778 (TCP, reserva do portal de contas)
rem
rem  As regras valem só para arcantia-host.exe e arcantia-server.exe desta pasta. As
rem  antigas desses programas são trocadas, inclusive os bloqueios que o Windows
rem  cria quando alguém cancela o aviso do firewall.
rem  O roteador é outra coisa: veja REDE no LEIA-ME.txt.
rem ===========================================================================
setlocal EnableExtensions
chcp 65001 >nul
cd /d "%~dp0"

set "GAME_PORT=%~1"
if not defined GAME_PORT set "GAME_PORT=7777"
set "ACCOUNTS_PORT=%~2"
if not defined ACCOUNTS_PORT set /a ACCOUNTS_PORT=GAME_PORT+1

rem Reabre como administrador se necessário.
net session >nul 2>&1
if errorlevel 1 (
    echo Pedindo permissão de administrador...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -ArgumentList '%GAME_PORT% %ACCOUNTS_PORT%' -Verb RunAs"
    exit /b 0
)

echo Liberando UDP %GAME_PORT% (jogo) e TCP %GAME_PORT%,%ACCOUNTS_PORT% (contas)...
for %%e in (arcantia-host arcantia-server) do (
    netsh advfirewall firewall delete rule name=all dir=in program="%~dp0%%e.exe" >nul 2>&1
    netsh advfirewall firewall add rule name="ARCANTIA %%e - jogo" dir=in action=allow ^
        program="%~dp0%%e.exe" protocol=UDP localport=%GAME_PORT% profile=any >nul || goto :fail
    netsh advfirewall firewall add rule name="ARCANTIA %%e - contas" dir=in action=allow ^
        program="%~dp0%%e.exe" protocol=TCP localport=%GAME_PORT%,%ACCOUNTS_PORT% profile=any >nul || goto :fail
)
echo.
echo Pronto. Regras criadas para:
echo   %~dp0arcantia-host.exe
echo   %~dp0arcantia-server.exe
echo Se mover a pasta do servidor, rode este script de novo.
pause
endlocal & exit /b 0

:fail
echo.
echo [ERRO] Não foi possível criar as regras do firewall.
pause
endlocal & exit /b 1
