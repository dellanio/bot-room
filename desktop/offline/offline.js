// A janela nativa intercepta o link "Tentar de novo" e refaz a conferência;
// aqui só escolhemos o idioma, damos o retorno visual e mostramos a porta procurada.
// O idioma vem no endereço (?lang=) ou, na primeira abertura, de window.__BOTROOM_LANG.
(function () {
  var LOGS = "<code>C:\\ProgramData\\BotRoom\\logs</code>";
  var TEXTS = {
    en: {
      title: "The BotRoom server is not responding",
      detail: "This panel looks for the server on this computer and got no answer.",
      detailPort: function (port) {
        return "This panel looks for the server on this computer, on port " + port + ", and got no answer.";
      },
      wait: "If you have just turned the computer on, wait a few seconds: the service may still be starting.",
      start: "Open <strong>Services</strong> from the Start menu, find <strong>BotRoom</strong> and click <strong>Start</strong>.",
      port: "If the service does not start, another program may be using the same port. See the log in " + LOGS + " or reinstall BotRoom.",
      retry: "Try again",
      idle: "Trying again by itself every 3 seconds…",
      trying: "Trying now…",
    },
    "pt-BR": {
      title: "O servidor do BotRoom não está respondendo",
      detail: "Este painel procura o servidor neste computador e não encontrou resposta.",
      detailPort: function (port) {
        return "Este painel procura o servidor neste computador, na porta " + port + ", e não encontrou resposta.";
      },
      wait: "Se você acabou de ligar o computador, aguarde alguns segundos: o serviço ainda pode estar iniciando.",
      start: "Abra <strong>Serviços</strong> no menu Iniciar, encontre <strong>BotRoom</strong> e clique em <strong>Iniciar</strong>.",
      port: "Se o serviço não inicia, outro programa pode estar usando a mesma porta. Veja o registro em " + LOGS + " ou reinstale o BotRoom.",
      retry: "Tentar de novo",
      idle: "Tentando de novo sozinho a cada 3 segundos…",
      trying: "Tentando agora…",
    },
    es: {
      title: "El servidor de BotRoom no responde",
      detail: "Este panel busca el servidor en este equipo y no obtuvo respuesta.",
      detailPort: function (port) {
        return "Este panel busca el servidor en este equipo, en el puerto " + port + ", y no obtuvo respuesta.";
      },
      wait: "Si acabas de encender el equipo, espera unos segundos: puede que el servicio aún esté iniciándose.",
      start: "Abre <strong>Servicios</strong> desde el menú Inicio, busca <strong>BotRoom</strong> y haz clic en <strong>Iniciar</strong>.",
      port: "Si el servicio no se inicia, puede que otro programa esté usando el mismo puerto. Mira el registro en " + LOGS + " o reinstala BotRoom.",
      retry: "Reintentar",
      idle: "Reintentando automáticamente cada 3 segundos…",
      trying: "Intentando ahora…",
    },
    "zh-CN": {
      title: "BotRoom 服务器没有响应",
      detail: "此面板在这台电脑上查找服务器，但没有得到响应。",
      detailPort: function (port) {
        return "此面板在这台电脑的 " + port + " 端口上查找服务器，但没有得到响应。";
      },
      wait: "如果你刚刚开机，请等待几秒钟：服务可能还在启动。",
      start: "从开始菜单打开<strong>服务</strong>，找到 <strong>BotRoom</strong>，然后点击<strong>启动</strong>。",
      port: "如果服务无法启动，可能有其他程序占用了同一个端口。请查看 " + LOGS + " 中的日志，或重新安装 BotRoom。",
      retry: "重试",
      idle: "每 3 秒自动重试一次…",
      trying: "正在重试…",
    },
  };

  var asked = new URLSearchParams(window.location.search).get("lang") || window.__BOTROOM_LANG;
  var lang = Object.prototype.hasOwnProperty.call(TEXTS, asked) ? asked : "en";
  var t = TEXTS[lang];
  var port = window.__BOTROOM_PORT;
  var byId = function (id) {
    return document.getElementById(id);
  };

  document.documentElement.lang = lang;
  byId("title").textContent = t.title;
  byId("detail").textContent = port ? t.detailPort(port) : t.detail;
  byId("tip-wait").textContent = t.wait;
  // textos fixos deste arquivo, com marcação: nada vem de fora
  byId("tip-start").innerHTML = t.start;
  byId("tip-port").innerHTML = t.port;
  byId("retry").textContent = t.retry;

  var status = byId("status");
  status.textContent = t.idle;
  byId("retry").addEventListener("click", function () {
    status.textContent = t.trying;
    setTimeout(function () {
      status.textContent = t.idle;
    }, 2500);
  });
})();
