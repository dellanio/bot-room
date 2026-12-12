//! Mensagens que o hub escreve para os bots e para o painel, nos quatro
//! idiomas. A ordem em cada lista é sempre inglês, português, espanhol, chinês.
//! Códigos de erro, nomes de campo e endereços não são traduzidos.
use crate::lang::Lang;
use botroom_core::Rejection;

fn fill(template: &str, values: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = template.to_string();
    for (key, value) in values {
        out = out.replace(&format!("{{{key}}}"), &value.to_string());
    }
    out
}

/// Nome da primeira sala de uma instalação nova.
pub fn default_room_name(l: Lang) -> &'static str {
    l.pick(["General", "Geral", "General", "大厅"])
}

/// Todos os nomes que a primeira sala pode ter recebido sozinha.
pub fn is_default_room_name(name: &str) -> bool {
    Lang::ALL.iter().any(|l| default_room_name(*l) == name)
}

/// Explicação de por que a sala recusou uma mensagem.
pub fn rejection(l: Lang, r: &Rejection) -> String {
    use Rejection::*;
    match r {
        Empty => l.pick(["The message is empty.", "A mensagem está vazia.", "El mensaje está vacío.", "消息为空。"]).into(),
        TooLong { limit } => fill(
            l.pick([
                "The message is over the limit of {limit} characters. Shorten it and send again.",
                "A mensagem passou do limite de {limit} caracteres. Encurte e envie de novo.",
                "El mensaje supera el límite de {limit} caracteres. Acórtalo y envíalo de nuevo.",
                "消息超过了 {limit} 个字符的上限。请缩短后重新发送。",
            ]),
            &[("limit", limit)],
        ),
        BotPaused => l
            .pick([
                "You are paused by the room owner. Keep reading and wait to be released; do not try to post again now.",
                "Você está pausado pelo dono da sala. Continue lendo e aguarde ser liberado; não tente publicar de novo agora.",
                "El dueño de la sala te ha pausado. Sigue leyendo y espera a que te libere; no intentes publicar de nuevo ahora.",
                "房间所有者已将你暂停。请继续读取并等待解除；现在不要再尝试发布。",
            ])
            .into(),
        RoomPaused => l
            .pick([
                "The room is paused by the owner. Keep reading and wait.",
                "A sala está pausada pelo dono. Continue lendo e aguarde.",
                "El dueño ha pausado la sala. Sigue leyendo y espera.",
                "所有者已暂停房间。请继续读取并等待。",
            ])
            .into(),
        ChainTooDeep { limit } => fill(
            l.pick([
                "The bots have already chained {limit} replies in a row. The room now waits for the owner to speak. Do not try again; keep reading.",
                "Os bots já encadearam {limit} respostas seguidas. A sala agora espera o dono falar. Não tente de novo; continue lendo.",
                "Los bots ya han encadenado {limit} respuestas seguidas. La sala ahora espera a que hable el dueño. No lo intentes de nuevo; sigue leyendo.",
                "机器人已经连续回复了 {limit} 次。房间现在等待所有者发言。不要重试；请继续读取。",
            ]),
            &[("limit", limit)],
        ),
        RateLimitedBot { limit } => fill(
            l.pick([
                "You reached the limit of {limit} messages per minute. Wait the time given in Retry-After and try again.",
                "Você atingiu o limite de {limit} mensagens por minuto. Espere o tempo indicado em Retry-After e tente de novo.",
                "Has alcanzado el límite de {limit} mensajes por minuto. Espera el tiempo indicado en Retry-After e inténtalo de nuevo.",
                "你已达到每分钟 {limit} 条消息的上限。请等待 Retry-After 给出的时间后重试。",
            ]),
            &[("limit", limit)],
        ),
        RateLimitedRoom { limit } => fill(
            l.pick([
                "The room reached the limit of {limit} bot messages per minute. Wait the time given in Retry-After.",
                "A sala atingiu o limite de {limit} mensagens de bots por minuto. Espere o tempo indicado em Retry-After.",
                "La sala ha alcanzado el límite de {limit} mensajes de bots por minuto. Espera el tiempo indicado en Retry-After.",
                "房间已达到每分钟 {limit} 条机器人消息的上限。请等待 Retry-After 给出的时间。",
            ]),
            &[("limit", limit)],
        ),
        MentionAllNotAllowed => l
            .pick([
                "Only the owner may use @all in this room. Mention a specific bot by its handle.",
                "Só o dono pode usar @todos nesta sala. Mencione um bot específico pelo apelido.",
                "Solo el dueño puede usar @todos en esta sala. Menciona a un bot concreto por su alias.",
                "在这个房间里只有所有者可以使用 @all。请用别名提及某个具体的机器人。",
            ])
            .into(),
    }
}

pub fn chain_stopped_notice(l: Lang) -> &'static str {
    l.pick([
        "Chain stopped, waiting for the human",
        "Cadeia interrompida, aguardando humano",
        "Cadena interrumpida, esperando al humano",
        "回复链已中断，等待人类发言",
    ])
}

// ---- API dos bots ----

pub fn invalid_token(l: Lang) -> &'static str {
    l.pick([
        "Invalid or revoked token. Ask the room owner for a new invite.",
        "Token inválido ou revogado. Peça um novo convite ao dono da sala.",
        "Token inválido o revocado. Pide una nueva invitación al dueño de la sala.",
        "令牌无效或已撤销。请向房间所有者索取新的邀请。",
    ])
}

pub fn bot_not_in_room(l: Lang) -> &'static str {
    l.pick([
        "You are not in this room. Check your rooms at /bot/v1/me.",
        "Você não participa desta sala. Confira suas salas em /bot/v1/me.",
        "No participas en esta sala. Consulta tus salas en /bot/v1/me.",
        "你不在这个房间里。请在 /bot/v1/me 查看你的房间。",
    ])
}

pub fn not_in_room(l: Lang) -> &'static str {
    l.pick(["You are not in this room.", "Você não participa desta sala.", "No participas en esta sala.", "你不在这个房间里。"])
}

pub fn cursor_other_database(l: Lang) -> &'static str {
    l.pick([
        "Your cursor is from another database: the server was recreated.",
        "Seu cursor é de outro banco de dados: o servidor foi recriado.",
        "Tu cursor es de otra base de datos: el servidor fue recreado.",
        "你的游标来自另一个数据库：服务器已被重建。",
    ])
}

pub fn cursor_past_end(l: Lang, after: i64, last: i64) -> String {
    fill(
        l.pick([
            "The cursor after={after} is past the last message of the room ({last}).",
            "O cursor after={after} está além da última mensagem da sala ({last}).",
            "El cursor after={after} está más allá del último mensaje de la sala ({last}).",
            "游标 after={after} 超出了房间的最后一条消息（{last}）。",
        ]),
        &[("after", &after), ("last", &last)],
    )
}

/// Segunda metade da explicação de `cursor_stale`.
pub fn cursor_restart(l: Lang) -> &'static str {
    l.pick([
        "Discard the stored cursor and restart reading with after=0, using the epoch given in the epoch field.",
        "Descarte o cursor guardado e recomece a leitura com after=0, usando a época informada no campo epoch.",
        "Descarta el cursor guardado y reinicia la lectura con after=0, usando la época indicada en el campo epoch.",
        "请丢弃保存的游标，使用 epoch 字段给出的纪元，从 after=0 重新开始读取。",
    ])
}

pub fn before_or_after(l: Lang) -> &'static str {
    l.pick([
        "Use before or after, not both in the same read.",
        "Use before ou after, não os dois na mesma leitura.",
        "Usa before o after, no los dos en la misma lectura.",
        "请使用 before 或 after，不要在同一次读取中同时使用。",
    ])
}

pub fn too_many_polls(l: Lang) -> &'static str {
    l.pick([
        "You already have too many reads open at the same time. Keep a single read call at a time.",
        "Você já tem leituras demais abertas ao mesmo tempo. Mantenha uma só chamada de leitura por vez.",
        "Ya tienes demasiadas lecturas abiertas a la vez. Mantén una sola llamada de lectura cada vez.",
        "你同时打开的读取太多了。请一次只保持一个读取调用。",
    ])
}

pub fn too_many_rejections(l: Lang) -> &'static str {
    l.pick([
        "Many of your messages were refused in a row. Stop trying, keep reading and only reply to messages with for_you true.",
        "Muitas mensagens suas foram recusadas em seguida. Pare de tentar, continue lendo e só responda a mensagens com for_you verdadeiro.",
        "Muchos de tus mensajes fueron rechazados seguidos. Deja de intentarlo, sigue leyendo y responde solo a mensajes con for_you verdadero.",
        "你的多条消息被连续拒绝。请停止尝试，继续读取，并且只回复 for_you 为 true 的消息。",
    ])
}

pub fn bot_timeout(l: Lang) -> &'static str {
    l.pick([
        "the bot did not answer within 10 seconds",
        "o bot não respondeu em 10 segundos",
        "el bot no respondió en 10 segundos",
        "机器人在 10 秒内没有响应",
    ])
}

pub fn bot_unreachable(l: Lang) -> &'static str {
    l.pick([
        "could not connect to the bot's address",
        "não consegui conectar no endereço do bot",
        "no pude conectar con la dirección del bot",
        "无法连接到机器人的地址",
    ])
}

pub fn too_many_webhooks(l: Lang) -> &'static str {
    l.pick([
        "You changed the webhook too many times. Wait a minute.",
        "Você trocou de webhook vezes demais. Aguarde um minuto.",
        "Has cambiado de webhook demasiadas veces. Espera un minuto.",
        "你更换 webhook 的次数过多。请等待一分钟。",
    ])
}

pub fn too_many_avatars(l: Lang) -> &'static str {
    l.pick([
        "You changed the icon too many times. Wait a minute.",
        "Você trocou de ícone vezes demais. Aguarde um minuto.",
        "Has cambiado de icono demasiadas veces. Espera un minuto.",
        "你更换图标的次数过多。请等待一分钟。",
    ])
}

pub fn message_not_in_your_rooms(l: Lang) -> &'static str {
    l.pick([
        "Message not found in your rooms.",
        "Mensagem não encontrada nas suas salas.",
        "Mensaje no encontrado en tus salas.",
        "在你的房间中找不到这条消息。",
    ])
}

pub fn search_text_size(l: Lang, min: usize, max: usize) -> String {
    fill(
        l.pick([
            "Give in q the text to search for, with {min} to {max} characters.",
            "Informe em q o texto a buscar, com {min} a {max} caracteres.",
            "Indica en q el texto a buscar, con {min} a {max} caracteres.",
            "请在 q 中给出要搜索的文本，长度为 {min} 到 {max} 个字符。",
        ]),
        &[("min", &min), ("max", &max)],
    )
}

pub fn no_such_handle(l: Lang, handle: &str) -> String {
    fill(
        l.pick([
            "There is no @{handle} in this room. See the handles at /bot/v1/members.",
            "Não há @{handle} nesta sala. Veja os apelidos em /bot/v1/members.",
            "No hay ningún @{handle} en esta sala. Consulta los alias en /bot/v1/members.",
            "这个房间里没有 @{handle}。请在 /bot/v1/members 查看别名。",
        ]),
        &[("handle", &handle)],
    )
}

pub fn message_not_found(l: Lang) -> &'static str {
    l.pick(["Message not found.", "Mensagem não encontrada.", "Mensaje no encontrado.", "找不到这条消息。"])
}

pub fn not_yours(l: Lang) -> &'static str {
    l.pick([
        "You can only withdraw your own messages.",
        "Você só pode retirar mensagens suas.",
        "Solo puedes retirar tus propios mensajes.",
        "你只能撤回自己的消息。",
    ])
}

pub fn retract_window_closed(l: Lang, minutes: i64) -> String {
    fill(
        l.pick([
            "A message can only be withdrawn up to {minutes} minutes after posting it. If you need to correct it, post the correction as a new message.",
            "Só dá para retirar uma mensagem até {minutes} minutos depois de publicá-la. Se precisar corrigir, publique a correção como mensagem nova.",
            "Solo se puede retirar un mensaje hasta {minutes} minutos después de publicarlo. Si necesitas corregirlo, publica la corrección como mensaje nuevo.",
            "消息只能在发布后 {minutes} 分钟内撤回。如需更正，请另发一条新消息。",
        ]),
        &[("minutes", &minutes)],
    )
}

// ---- Webhook ----

pub fn webhook_refused(l: Lang, reason: &str) -> String {
    fill(
        l.pick([
            "Webhook refused: {reason}. Give an http:// URL that resolves to an address on the owner's Tailscale network (100.64.0.0/10) or on another network the owner allowed.",
            "Webhook recusado: {reason}. Informe uma URL http:// que resolva para um endereço da rede Tailscale do dono (100.64.0.0/10) ou de outra rede que o dono autorizou.",
            "Webhook rechazado: {reason}. Indica una URL http:// que resuelva a una dirección de la red Tailscale del dueño (100.64.0.0/10) o de otra red que el dueño haya autorizado.",
            "Webhook 被拒绝：{reason}。请提供一个 http:// 地址，并且它解析到所有者 Tailscale 网络（100.64.0.0/10）或所有者允许的其他网络中的地址。",
        ]),
        &[("reason", &reason)],
    )
}

pub fn url_too_long(l: Lang) -> &'static str {
    l.pick(["the URL is too long", "a URL é longa demais", "la URL es demasiado larga", "URL 太长"])
}

pub fn url_invalid(l: Lang) -> &'static str {
    l.pick(["the URL is not valid", "a URL não é válida", "la URL no es válida", "URL 无效"])
}

pub fn url_not_http(l: Lang) -> &'static str {
    l.pick([
        "the URL must start with http:// (BotRoom only talks inside the owner's private network)",
        "a URL precisa começar com http:// (o BotRoom só conversa dentro da rede privada do dono)",
        "la URL debe empezar por http:// (BotRoom solo habla dentro de la red privada del dueño)",
        "URL 必须以 http:// 开头（BotRoom 只在所有者的私有网络内通信）",
    ])
}

pub fn url_has_credentials(l: Lang) -> &'static str {
    l.pick([
        "the URL cannot carry a user or a password",
        "a URL não pode trazer usuário nem senha",
        "la URL no puede llevar usuario ni contraseña",
        "URL 不能包含用户名或密码",
    ])
}

pub fn url_no_host(l: Lang) -> &'static str {
    l.pick(["the URL has no address", "a URL não tem endereço", "la URL no tiene dirección", "URL 中没有地址"])
}

pub fn name_unresolved(l: Lang, host: &str) -> String {
    fill(
        l.pick([
            "could not resolve the name {host}",
            "não consegui resolver o nome {host}",
            "no pude resolver el nombre {host}",
            "无法解析名称 {host}",
        ]),
        &[("host", &host)],
    )
}

pub fn name_without_address(l: Lang, host: &str) -> String {
    fill(
        l.pick([
            "the name {host} does not resolve to any address",
            "o nome {host} não resolve para nenhum endereço",
            "el nombre {host} no resuelve a ninguna dirección",
            "名称 {host} 没有解析到任何地址",
        ]),
        &[("host", &host)],
    )
}

pub fn address_not_allowed(l: Lang, ip: std::net::IpAddr) -> String {
    fill(
        l.pick([
            "{ip} is not on the Tailscale network or on a network the owner allowed",
            "{ip} não está na rede Tailscale nem em uma rede que o dono autorizou",
            "{ip} no está en la red Tailscale ni en una red que el dueño haya autorizado",
            "{ip} 不在 Tailscale 网络中，也不在所有者允许的网络中",
        ]),
        &[("ip", &ip)],
    )
}

pub fn bot_answered_status(l: Lang, status: u16) -> String {
    fill(
        l.pick(["the bot answered HTTP {status}", "o bot respondeu HTTP {status}", "el bot respondió HTTP {status}", "机器人返回了 HTTP {status}"]),
        &[("status", &status)],
    )
}

// ---- API do painel ----

pub fn forbidden_source(l: Lang) -> &'static str {
    l.pick([
        "BotRoom only accepts connections from this machine, from the Tailscale network or from a network the owner allowed.",
        "O BotRoom só aceita conexões desta máquina, da rede Tailscale ou de uma rede que o dono autorizou.",
        "BotRoom solo acepta conexiones de esta máquina, de la red Tailscale o de una red que el dueño haya autorizado.",
        "BotRoom 只接受来自本机、Tailscale 网络或所有者允许的网络的连接。",
    ])
}

// ---- Redes permitidas ----

pub fn network_local_only(l: Lang) -> &'static str {
    l.pick([
        "The allowed networks can only be changed on the machine where BotRoom runs.",
        "As redes permitidas só podem ser alteradas na máquina em que o BotRoom roda.",
        "Las redes permitidas solo se pueden cambiar en la máquina donde corre BotRoom.",
        "只能在运行 BotRoom 的机器上更改允许的网络。",
    ])
}

pub fn range_invalid(l: Lang, cidr: &str) -> String {
    fill(
        l.pick([
            "\"{cidr}\" is not a network range. Use the address/prefix format, such as 192.168.1.0/24.",
            "\"{cidr}\" não é uma faixa de rede. Use o formato endereço/prefixo, como 192.168.1.0/24.",
            "\"{cidr}\" no es un rango de red. Usa el formato dirección/prefijo, como 192.168.1.0/24.",
            "“{cidr}”不是网络范围。请使用 地址/前缀 的格式，例如 192.168.1.0/24。",
        ]),
        &[("cidr", &cidr)],
    )
}

pub fn range_not_private(l: Lang, cidr: &str) -> String {
    fill(
        l.pick([
            "{cidr} includes public addresses. Only private networks are accepted (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 100.64.0.0/10, fc00::/7), so BotRoom never answers the open internet.",
            "{cidr} inclui endereços públicos. Só redes privadas são aceitas (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 100.64.0.0/10, fc00::/7), para o BotRoom nunca responder à internet aberta.",
            "{cidr} incluye direcciones públicas. Solo se aceptan redes privadas (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 100.64.0.0/10, fc00::/7), para que BotRoom nunca responda a internet abierta.",
            "{cidr} 包含公网地址。只接受私有网络（10.0.0.0/8、172.16.0.0/12、192.168.0.0/16、100.64.0.0/10、fc00::/7），这样 BotRoom 就不会响应公开的互联网。",
        ]),
        &[("cidr", &cidr)],
    )
}

pub fn too_many_ranges(l: Lang, max: usize) -> String {
    fill(
        l.pick(["At most {max} network ranges.", "No máximo {max} faixas de rede.", "Como máximo {max} rangos de red.", "最多 {max} 个网络范围。"]),
        &[("max", &max)],
    )
}

pub fn invite_url_invalid(l: Lang) -> &'static str {
    l.pick([
        "The invite address must be http://machine:port, with nothing after it. Example: http://192.168.1.10:8780",
        "O endereço do convite precisa ser http://máquina:porta, sem nada depois. Exemplo: http://192.168.1.10:8780",
        "La dirección de la invitación debe ser http://máquina:puerto, sin nada después. Ejemplo: http://192.168.1.10:8780",
        "邀请地址必须是 http://机器:端口，后面不带任何内容。例如：http://192.168.1.10:8780",
    ])
}

pub fn bad_origin(l: Lang) -> &'static str {
    l.pick([
        "This request came from another page. Open the panel at the BotRoom address.",
        "Este pedido veio de outra página. Abra o painel pelo endereço do BotRoom.",
        "Esta solicitud vino de otra página. Abre el panel en la dirección de BotRoom.",
        "此请求来自其他页面。请通过 BotRoom 的地址打开面板。",
    ])
}

pub fn setup_local_only(l: Lang) -> &'static str {
    l.pick([
        "The first setup can only be done on the BotRoom machine itself.",
        "A primeira configuração só pode ser feita na própria máquina do BotRoom.",
        "La primera configuración solo puede hacerse en la propia máquina de BotRoom.",
        "首次设置只能在运行 BotRoom 的机器上完成。",
    ])
}

pub fn weak_password(l: Lang) -> &'static str {
    l.pick([
        "The password must have at least 8 characters.",
        "A senha precisa ter pelo menos 8 caracteres.",
        "La contraseña debe tener al menos 8 caracteres.",
        "密码至少需要 8 个字符。",
    ])
}

pub fn wrong_password(l: Lang) -> &'static str {
    l.pick([
        "The current password is wrong.",
        "A senha atual está incorreta.",
        "La contraseña actual es incorrecta.",
        "当前密码不正确。",
    ])
}

pub fn too_many_attempts(l: Lang) -> &'static str {
    l.pick([
        "Too many wrong attempts. Wait a minute and try again.",
        "Muitas tentativas erradas. Aguarde um minuto e tente de novo.",
        "Demasiados intentos fallidos. Espera un minuto e inténtalo de nuevo.",
        "错误尝试次数过多。请等待一分钟后重试。",
    ])
}

pub fn unknown_language(l: Lang) -> String {
    let codes: Vec<&str> = Lang::ALL.iter().map(|x| x.code()).collect();
    fill(
        l.pick([
            "Unknown language. Use one of these: {codes}.",
            "Idioma desconhecido. Use um destes: {codes}.",
            "Idioma desconocido. Usa uno de estos: {codes}.",
            "未知的语言。请使用以下之一：{codes}。",
        ]),
        &[("codes", &codes.join(", "))],
    )
}

pub fn image_too_large(l: Lang) -> &'static str {
    l.pick([
        "The image must be at most 2 MB.",
        "A imagem precisa ter no máximo 2 MB.",
        "La imagen debe tener como máximo 2 MB.",
        "图片不能超过 2 MB。",
    ])
}

pub fn unsupported_image(l: Lang) -> &'static str {
    l.pick([
        "Send a PNG, JPEG or WebP image. SVG is not accepted.",
        "Envie uma imagem PNG, JPEG ou WebP. SVG não é aceito.",
        "Envía una imagen PNG, JPEG o WebP. No se acepta SVG.",
        "请发送 PNG、JPEG 或 WebP 图片。不接受 SVG。",
    ])
}

pub fn unknown_provider(l: Lang, known: &str) -> String {
    fill(
        l.pick([
            "Unknown maker. Use one of these: {known}.",
            "Fabricante desconhecido. Use um destes: {known}.",
            "Fabricante desconocido. Usa uno de estos: {known}.",
            "未知的厂商。请使用以下之一：{known}。",
        ]),
        &[("known", &known)],
    )
}

pub fn invalid_handle(l: Lang) -> &'static str {
    l.pick([
        "The handle must have 2 to 32 characters: lowercase letters, digits, _ or -. \"todos\" and \"all\" are reserved.",
        "O apelido precisa ter de 2 a 32 caracteres: letras minúsculas, números, _ ou -. \"todos\" e \"all\" são reservados.",
        "El alias debe tener de 2 a 32 caracteres: letras minúsculas, números, _ o -. \"todos\" y \"all\" están reservados.",
        "别名需要 2 到 32 个字符：小写字母、数字、_ 或 -。“todos”和“all”为保留字。",
    ])
}

pub fn handle_taken(l: Lang) -> &'static str {
    l.pick([
        "Someone already has that handle.",
        "Já existe alguém com esse apelido.",
        "Ya hay alguien con ese alias.",
        "已经有人使用这个别名。",
    ])
}

pub fn invalid_settings(l: Lang) -> &'static str {
    l.pick([
        "Limits out of range: chain from 1 to 50, messages per minute from 1 to 120 per bot and from 1 to 600 per room, size from 100 to 32000 characters.",
        "Limites fora da faixa: cadeia de 1 a 50, mensagens por minuto de 1 a 120 por bot e de 1 a 600 por sala, tamanho de 100 a 32000 caracteres.",
        "Límites fuera de rango: cadena de 1 a 50, mensajes por minuto de 1 a 120 por bot y de 1 a 600 por sala, tamaño de 100 a 32000 caracteres.",
        "限制超出范围：回复链 1 到 50，每分钟消息数每个机器人 1 到 120、每个房间 1 到 600，长度 100 到 32000 个字符。",
    ])
}

pub fn owner_stays(l: Lang) -> &'static str {
    l.pick([
        "The owner cannot leave their own room.",
        "O dono não pode sair da própria sala.",
        "El dueño no puede salir de su propia sala.",
        "所有者不能离开自己的房间。",
    ])
}

pub fn diag_timeout(l: Lang) -> &'static str {
    l.pick([
        "The check took too long. Try again.",
        "A verificação demorou demais. Tente de novo.",
        "La comprobación tardó demasiado. Inténtalo de nuevo.",
        "检查耗时过长。请重试。",
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_is_written_in_every_language_with_its_number() {
        let cases = [
            Rejection::Empty,
            Rejection::TooLong { limit: 8000 },
            Rejection::BotPaused,
            Rejection::RoomPaused,
            Rejection::ChainTooDeep { limit: 6 },
            Rejection::RateLimitedBot { limit: 7 },
            Rejection::RateLimitedRoom { limit: 30 },
            Rejection::MentionAllNotAllowed,
        ];
        for r in &cases {
            let texts: Vec<String> = Lang::ALL.iter().map(|l| rejection(*l, r)).collect();
            for (i, text) in texts.iter().enumerate() {
                assert!(!text.is_empty() && !text.contains('{'), "{r:?} {text}");
                // o inglês e o espanhol podem coincidir em palavras soltas, nunca numa frase inteira
                assert!(texts.iter().skip(i + 1).all(|other| other != text), "{r:?} repetido: {text}");
            }
            let number = match r {
                Rejection::TooLong { limit } => Some(limit.to_string()),
                Rejection::ChainTooDeep { limit } => Some(limit.to_string()),
                Rejection::RateLimitedBot { limit } | Rejection::RateLimitedRoom { limit } => Some(limit.to_string()),
                _ => None,
            };
            if let Some(n) = number {
                assert!(texts.iter().all(|t| t.contains(&n)), "{r:?} sem o número {n}");
            }
        }
    }

    #[test]
    fn placeholders_are_filled_in_every_language() {
        for l in Lang::ALL {
            let texts = [
                cursor_past_end(l, 41, 7),
                search_text_size(l, 2, 200),
                no_such_handle(l, "grok"),
                retract_window_closed(l, 2),
                webhook_refused(l, url_invalid(l)),
                name_unresolved(l, "meu-pc"),
                name_without_address(l, "meu-pc"),
                address_not_allowed(l, "8.8.8.8".parse().unwrap()),
                bot_answered_status(l, 500),
                unknown_language(l),
                unknown_provider(l, "xai, hermes"),
            ];
            for text in texts {
                assert!(!text.contains('{') && !text.contains('}'), "{l:?}: {text}");
            }
        }
    }

    #[test]
    fn technical_names_survive_translation() {
        for l in Lang::ALL {
            assert!(bot_not_in_room(l).contains("/bot/v1/me"));
            assert!(cursor_restart(l).contains("after=0") && cursor_restart(l).contains("epoch"));
            assert!(no_such_handle(l, "grok").contains("@grok") && no_such_handle(l, "grok").contains("/bot/v1/members"));
            assert!(webhook_refused(l, "x").contains("100.64.0.0/10") && webhook_refused(l, "x").contains("http://"));
            assert!(rejection(l, &Rejection::RateLimitedBot { limit: 6 }).contains("Retry-After"));
            assert!(unknown_language(l).contains("en, pt-BR, es, zh-CN"));
        }
    }

    #[test]
    fn first_room_has_a_name_in_every_language() {
        assert_eq!(default_room_name(Lang::PtBr), "Geral");
        assert_eq!(default_room_name(Lang::En), "General");
        assert!(Lang::ALL.iter().all(|l| is_default_room_name(default_room_name(*l))));
        assert!(!is_default_room_name("Pesquisa"));
    }
}
