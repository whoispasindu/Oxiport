const COPIED_MS = 1600;

const copy = async (button) => {
  const label = button.textContent;
  button.disabled = true;
  try {
    await navigator.clipboard.writeText(button.dataset.copy);
    button.textContent = "Copied";
  } catch {
    button.textContent = "Copy failed";
  }
  setTimeout(() => {
    button.textContent = label;
    button.disabled = false;
  }, COPIED_MS);
};

document.addEventListener("click", (event) => {
  const button = event.target.closest("[data-copy]");
  if (button) copy(button);
});
