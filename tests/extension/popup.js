document.querySelector("input").oninput = (event) => {
  if (event.target.value == "w") {
    chrome.windows.create({ url: "window.html", type: "popup", width: 320, height: 240 });
    return;
  }
  chrome.action.setBadgeText({ text: event.target.value });
};
