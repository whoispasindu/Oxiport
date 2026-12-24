/** Lets a button switch a list between its first entries and all of them. */
export const foldable = (button) => {
  let items = [];
  let first = Infinity;

  const show = (open) => {
    button.ariaExpanded = String(open);
    button.textContent = open ? "Show fewer" : `Show all ${items.length}`;
    button.hidden = items.length <= first;
    items.forEach((item, at) => {
      item.hidden = !open && at >= first;
    });
  };

  button.addEventListener("click", () => {
    const open = button.ariaExpanded !== "true";
    show(open);
    if (!open) button.scrollIntoView({ block: "center", behavior: "instant" });
  });

  return (next, folded = true) => {
    items = next;
    first = folded ? Number(button.dataset.more) : Infinity;
    show(false);
  };
};
