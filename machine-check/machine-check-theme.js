// The editor's theme (next-themes: "light", "dark" or "system" under localStorage "theme"; this
// window shares the editor's storage), applied before the page paints.
(function () {
  let theme = "system";
  try {
    theme = localStorage.getItem("theme") || "system";
  } catch {}
  const dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.style.colorScheme = dark ? "dark" : "light";
})();
