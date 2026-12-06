; Ganchos do instalador do BotRoom (NSIS, gerado pelo Tauri).
; O hub é instalado ao lado do painel como botroom-hub.exe e sabe se
; registrar como serviço: aqui só o chamamos nos momentos certos.

!macro NSIS_HOOK_PREINSTALL
  ; Reinstalação por cima: o serviço precisa soltar o arquivo antes da cópia.
  ${If} ${FileExists} "$INSTDIR\botroom-hub.exe"
    DetailPrint "Parando o serviço BotRoom..."
    nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service stop'
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Registrando e iniciando o serviço BotRoom..."
  nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service install'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "O BotRoom foi copiado, mas o serviço não iniciou.$\r$\n$\r$\nA causa mais comum é outro programa usando a mesma porta. Abra o BotRoom para ver o motivo e o que fazer." /SD IDOK
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode = 1
    ; atualização: só solta os arquivos, os dados e o serviço continuam
    nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service stop'
    Pop $0
  ${Else}
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Apagar também as salas, mensagens e configurações do BotRoom?$\r$\n$\r$\nEscolha Não para manter tudo: se você reinstalar depois, a sala volta como estava." /SD IDNO IDYES botroom_purge
      DetailPrint "Removendo o serviço BotRoom (dados mantidos)..."
      nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service uninstall'
      Pop $0
      Goto botroom_removed
    botroom_purge:
      DetailPrint "Removendo o serviço BotRoom e os dados..."
      nsExec::ExecToLog '"$INSTDIR\botroom-hub.exe" service uninstall --purge-data'
      Pop $0
    botroom_removed:
  ${EndIf}
!macroend
