// A janela nativa intercepta o link "Tentar de novo" e refaz a conferência;
// aqui só damos o retorno visual e mostramos a porta procurada.
(function () {
  var port = window.__BOTROOM_PORT;
  if (port) {
    document.getElementById("detail").textContent =
      "Este painel procura o servidor neste computador, na porta " + port + ", e não encontrou resposta.";
  }
  var status = document.getElementById("status");
  var idle = status.textContent;
  document.getElementById("retry").addEventListener("click", function () {
    status.textContent = "Tentando agora…";
    setTimeout(function () {
      status.textContent = idle;
    }, 2500);
  });
})();
