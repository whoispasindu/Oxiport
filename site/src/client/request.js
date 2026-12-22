const request = document.querySelector("[data-request]");

request?.addEventListener("submit", () => {
  request.elements.title.value = `Request: ${request.elements.library.value.trim()}`;
});
