document.querySelector("input").oninput = (event) => {
  // Which unloads it with its window open.
  if (event.target.value == "r") {
    chrome.runtime.reload();
    return;
  }
  chrome.action.setBadgeText({ text: event.target.value });
};
