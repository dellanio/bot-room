# Funções de assinatura, para os outros scripts desta pasta carregarem com "source".
# A chave já precisa estar no chaveiro do gpg (o release.yml importa do segredo).
#   BOTROOM_GPG_KEY         impressão digital ou e-mail da chave de assinatura
#   BOTROOM_GPG_PASSPHRASE  a senha dela (vazia se a chave não tem senha)
# A senha vai para um arquivo temporário só do dono, nunca para a linha de comando.
: "${BOTROOM_GPG_KEY:?defina BOTROOM_GPG_KEY com a chave de assinatura}"
_senha="$(mktemp)"
chmod 600 "$_senha"
printf '%s' "${BOTROOM_GPG_PASSPHRASE:-}" >"$_senha"
trap 'rm -f "$_senha"' EXIT

assina() { # assina <argumentos do gpg>
    gpg --batch --yes --no-tty --pinentry-mode loopback --passphrase-file "$_senha" \
        --digest-algo SHA256 --local-user "$BOTROOM_GPG_KEY" "$@"
}

assina_rpm() { # assina_rpm <arquivo.rpm>: grava a assinatura dentro do pacote
    rpm --define "_gpg_name $BOTROOM_GPG_KEY" \
        --define "__gpg $(command -v gpg)" \
        --define "__gpg_sign_cmd %{__gpg} gpg --batch --no-tty --no-armor --pinentry-mode loopback --passphrase-file $_senha --digest-algo SHA256 -u \"%{_gpg_name}\" -sbo %{__signature_filename} %{__plaintext_filename}" \
        --addsign "$1"
}

rpm_assinado() { # rpm_assinado <arquivo.rpm>: verdadeiro se o pacote traz assinatura
    ! rpm -qp --qf '%{RSAHEADER:pgpsig}%{DSAHEADER:pgpsig}%{SIGPGP:pgpsig}%{SIGGPG:pgpsig}' "$1" 2>/dev/null | grep -qx '\((none)\)*'
}
