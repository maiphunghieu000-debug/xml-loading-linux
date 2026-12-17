// Lắng nghe mọi tab khi vừa mở hoặc tải dữ liệu
chrome.tabs.onUpdated.addListener(async (tabId, changeInfo, tab) => {
  if (changeInfo.status === "loading" && tab.url) {
    const urlLower = tab.url.toLowerCase();

    // Phát hiện người dùng mở file XML từ ổ cứng máy tính
    if (urlLower.startsWith("file://") && urlLower.endsWith(".xml")) {
      try {
        // 1. Service Worker đọc trực tiếp nội dung file XML từ ổ cứng
        const response = await fetch(tab.url);
        const xmlText = await response.text();

        // 2. Lấy tên file gốc
        const fileName = decodeURIComponent(tab.url.split("/").pop() || "hoadon.xml");

        // 3. Lưu vào bộ nhớ tạm của Extension
        await chrome.storage.local.set({
          pendingXmlData: {
            content: xmlText,
            name: fileName,
            time: Date.now()
          }
        });

        // 4. Chuyển hướng ngay tab hiện tại sang tracuuhoadon.vn
        chrome.tabs.update(tabId, {
          url: "https://tracuuhoadon.vn/#/?from_local=1"
        });
      } catch (err) {
        console.error("Lỗi đọc file XML ngầm:", err);
      }
    }
  }
});