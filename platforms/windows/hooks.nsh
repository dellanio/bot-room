; Ganchos do instalador do BotRoom (NSIS, gerado pelo Tauri).
; O hub é instalado ao lado do painel como botroom-hub.exe e sabe se
; registrar como serviço: aqui só o chamamos nos momentos certos.
;
; O instalador fala inglês, português, espanhol e chinês simplificado. A
; primeira coisa que ele mostra é a escolha do idioma, com o inglês já
; marcado; a escolha vai para o hub, que a usa no painel e no convite dos bots.

; ---- Ícone no topo das telas -------------------------------------------
; A imagem do topo (icons/installer-header.bmp) traz o ícone do app à direita,
; onde o texto do título não chega.
!define MUI_HEADERIMAGE_RIGHT

; ---- Escolha do idioma -------------------------------------------------
; A macro do NSIS marcaria o idioma do Windows. Esta marca sempre o inglês,
; e não pergunta nada em instalação silenciosa, passiva ou de atualização.
; Quem já instalou antes mantém o idioma que escolheu (fica no registro).
!macroundef MUI_LANGDLL_DISPLAY
!macro MUI_LANGDLL_DISPLAY
  !insertmacro MUI_LANGDLL_VARIABLES
  ReadRegStr $mui.LangDLL.RegistryLanguage "${MUI_LANGDLL_REGISTRY_ROOT}" "${MUI_LANGDLL_REGISTRY_KEY}" "${MUI_LANGDLL_REGISTRY_VALUENAME}"
  ${If} $mui.LangDLL.RegistryLanguage != ""
    StrCpy $LANGUAGE $mui.LangDLL.RegistryLanguage
  ${Else}
    StrCpy $LANGUAGE 1033
    Push $0
    StrCpy $0 "ask"
    ${If} ${Silent}
      StrCpy $0 "quiet"
    ${EndIf}
    ClearErrors
    ${GetOptions} $CMDLINE "/P" $BotRoomText
    ${IfNot} ${Errors}
      StrCpy $0 "quiet"
    ${EndIf}
    ClearErrors
    ${GetOptions} $CMDLINE "/UPDATE" $BotRoomText
    ${IfNot} ${Errors}
      StrCpy $0 "quiet"
    ${EndIf}
    ClearErrors
    ${If} $0 == "ask"
      Pop $0
      LangDLL::LangDialog "BotRoom" "Please select a language." AC ${MUI_LANGDLL_LANGUAGES_CP} ""
      Pop $LANGUAGE
      ${If} $LANGUAGE == "cancel"
        Abort
      ${EndIf}
    ${Else}
      Pop $0
    ${EndIf}
  ${EndIf}
!macroend

; ---- Textos dos ganchos, no idioma escolhido ---------------------------
Var BotRoomText

; Guarda em $BotRoomText o texto do idioma do instalador.
; 1033 inglês, 1046 português do Brasil, 1034 e 3082 espanhol, 2052 chinês simplificado.
!macro BOTROOM_TEXT EN PT ES ZH
  ${If} $LANGUAGE == 1046
    StrCpy $BotRoomText "${PT}"
  ${ElseIf} $LANGUAGE == 1034
    StrCpy $BotRoomText "${ES}"
  ${ElseIf} $LANGUAGE == 3082
    StrCpy $BotRoomText "${ES}"
  ${ElseIf} $LANGUAGE == 2052
    StrCpy $BotRoomText "${ZH}"
  ${Else}
    StrCpy $BotRoomText "${EN}"
  ${EndIf}
!macroend

; ---- Bots que escutam nesta máquina --------------------------------------
; Um bot ligado por "botroom-hub listen" roda o mesmo botroom-hub.exe do
; serviço e segura o arquivo aberto: com ele no ar a cópia falha no meio.
; Depois de parar o serviço, encerra o que sobrou rodando a partir desta
; pasta, e só desta: uma cópia do hub em outro lugar não é tocada. Quem
; mantém o bot ligado (uma tarefa agendada, um vigia) o reabre sozinho, já
; com o arquivo novo.
!macro BOTROOM_CLOSE_HUB
  !insertmacro BOTROOM_TEXT "Closing the bots listening on this computer..." "Encerrando os bots que escutam neste computador..." "Cerrando los bots que escuchan en este equipo..." "正在关闭在此电脑上监听的机器人..."
  DetailPrint "$BotRoomText"
  nsExec::ExecToLog `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$$i = @(Get-CimInstance Win32_Process | Where-Object { $$_.ExecutablePath -eq '$INSTDIR\botroom-hub.exe' } | ForEach-Object { $$_.ProcessId }); if ($$i) { Stop-Process -Id $$i -Force -ErrorAction SilentlyContinue; Wait-Process -Id $$i -Timeout 10 -ErrorAction SilentlyContinue }"`
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  ; Reinstalação por cima: o serviço precisa soltar o arquivo antes da cópia.
  ${If} ${FileExists} "$INSTDIR\botroom-hub.exe"
    !insertmacro BOTROOM_TEXT "Stopping the BotRoom service..." "Parando o serviço BotRoom..." "Deteniendo el servicio BotRoom..." "正在停止 BotRoom 服务..."
    DetailPrint "$BotRoomText"
    nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service stop'
    Pop $0
    ${If} $0 != "0"
      !insertmacro BOTROOM_TEXT "Could not stop the BotRoom service, so the files cannot be replaced.$\r$\n$\r$\nOpen Services from the Start menu, stop BotRoom and run this installer again." "Não consegui parar o serviço BotRoom, então os arquivos não podem ser trocados.$\r$\n$\r$\nAbra Serviços no menu Iniciar, pare o BotRoom e execute este instalador de novo." "No pude detener el servicio BotRoom, así que los archivos no se pueden reemplazar.$\r$\n$\r$\nAbre Servicios desde el menú Inicio, detén BotRoom y ejecuta este instalador de nuevo." "无法停止 BotRoom 服务，因此不能替换文件。$\r$\n$\r$\n请从开始菜单打开“服务”，停止 BotRoom，然后重新运行此安装程序。"
      MessageBox MB_OK|MB_ICONSTOP "$BotRoomText" /SD IDOK
      !insertmacro BOTROOM_TEXT "The BotRoom service did not stop." "O serviço BotRoom não parou." "El servicio BotRoom no se detuvo." "BotRoom 服务没有停止。"
      Abort "$BotRoomText"
    ${EndIf}
    !insertmacro BOTROOM_CLOSE_HUB
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro BOTROOM_TEXT "Registering and starting the BotRoom service..." "Registrando e iniciando o serviço BotRoom..." "Registrando e iniciando el servicio BotRoom..." "正在注册并启动 BotRoom 服务..."
  DetailPrint "$BotRoomText"
  ; o idioma escolhido aqui só vale para instalação nova: o hub não troca o que já estava guardado
  nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service install --installer-lang $LANGUAGE'
  Pop $0
  ${If} $0 != "0"
    !insertmacro BOTROOM_TEXT "BotRoom was copied, but setting up the service did not finish.$\r$\n$\r$\nThe most common cause is another program using the same port. Open BotRoom to see whether the server responds; the reason is recorded in C:\ProgramData\BotRoom\logs." "O BotRoom foi copiado, mas a preparação do serviço não terminou.$\r$\n$\r$\nA causa mais comum é outro programa usando a mesma porta. Abra o BotRoom para ver se o servidor responde; o motivo fica registrado em C:\ProgramData\BotRoom\logs." "BotRoom se copió, pero la preparación del servicio no terminó.$\r$\n$\r$\nLa causa más común es otro programa usando el mismo puerto. Abre BotRoom para ver si el servidor responde; el motivo queda registrado en C:\ProgramData\BotRoom\logs." "BotRoom 已复制，但服务的准备工作没有完成。$\r$\n$\r$\n最常见的原因是其他程序占用了同一个端口。请打开 BotRoom 查看服务器是否有响应；原因记录在 C:\ProgramData\BotRoom\logs 中。"
    MessageBox MB_OK|MB_ICONEXCLAMATION "$BotRoomText" /SD IDOK
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode = 1
    ; atualização: só solta os arquivos, os dados e o serviço continuam
    nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service stop'
    Pop $0
    !insertmacro BOTROOM_CLOSE_HUB
  ${Else}
    !insertmacro BOTROOM_TEXT "Also delete BotRoom's rooms, messages and settings?$\r$\n$\r$\nChoose No to keep everything: if you reinstall later, the room comes back as it was." "Apagar também as salas, mensagens e configurações do BotRoom?$\r$\n$\r$\nEscolha Não para manter tudo: se você reinstalar depois, a sala volta como estava." "¿Borrar también las salas, los mensajes y la configuración de BotRoom?$\r$\n$\r$\nElige No para conservarlo todo: si lo reinstalas después, la sala vuelve como estaba." "是否同时删除 BotRoom 的房间、消息和设置？$\r$\n$\r$\n选择“否”可保留全部内容：以后重新安装时，房间会恢复原样。"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$BotRoomText" /SD IDNO IDYES botroom_purge
      !insertmacro BOTROOM_TEXT "Removing the BotRoom service (data kept)..." "Removendo o serviço BotRoom (dados mantidos)..." "Quitando el servicio BotRoom (datos conservados)..." "正在移除 BotRoom 服务（保留数据）..."
      DetailPrint "$BotRoomText"
      nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service uninstall'
      Pop $0
      Goto botroom_removed
    botroom_purge:
      !insertmacro BOTROOM_TEXT "Removing the BotRoom service and its data..." "Removendo o serviço BotRoom e os dados..." "Quitando el servicio BotRoom y sus datos..." "正在移除 BotRoom 服务和数据..."
      DetailPrint "$BotRoomText"
      nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service uninstall --purge-data'
      Pop $0
    botroom_removed:
    ; o serviço já saiu; um bot ainda escutando impediria apagar o botroom-hub.exe
    !insertmacro BOTROOM_CLOSE_HUB
  ${EndIf}
!macroend
