const storageKey = "sakura-seats-text-size-v1";
const shell = document.querySelector(".app-shell");
const bar = shell.querySelector(".textsize-bar");
const buttons = [...bar.querySelectorAll("[data-textsize-option]")];

function applySize(size) {
  shell.dataset.textsize = size;
  for (const button of buttons) {
    button.setAttribute("aria-pressed", String(button.dataset.textsizeOption === size));
  }
}

try {
  if (localStorage.getItem(storageKey) === "large") applySize("large");
} catch {
  // The controls still work when browser storage is disabled.
}

for (const button of buttons) {
  button.addEventListener("click", () => {
    const size = button.dataset.textsizeOption;
    applySize(size);
    try {
      localStorage.setItem(storageKey, size);
    } catch {
      // Keep the selection for the current page.
    }
  });
}

bar.hidden = false;
