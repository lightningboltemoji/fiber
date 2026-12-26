chrome.action.setBadgeText({ text: "7" });
// An app of the desktop's (../native_host.py).
chrome.runtime.sendNativeMessage("fiber.test", { from: "extension" });
