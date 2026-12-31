import init from "./viewr-ops-site.js";

try {
  await init();
} catch (problem) {
  console.error(problem);
  document.getElementById("state").textContent = "The views could not be loaded. Reload the page, or try another browser.";
}
