(function () {
  console.log("AutoXmlViewer: Đã kích hoạt trên trang tracuuhoadon.vn");

  function processXmlAndUpload(xmlText, fileName) {
    if (!xmlText) return;

    let attempts = 0;
    const maxAttempts = 150; // Quét trong 30 giây để đợi React mount xong DOM

    const timer = setInterval(() => {
      attempts++;

      // Tìm thẻ input upload dạng file
      const fileInput = document.querySelector("input[type='file']");
      const dropZone =
        document.querySelector(".ant-upload-drag") ||
        document.querySelector("[class*='upload']") ||
        document.querySelector("[class*='p-fileupload']") ||
        fileInput?.parentElement ||
        fileInput?.closest("div");

      if (fileInput) {
        clearInterval(timer);

        try {
          // Tạo File object từ chuỗi XML UTF-8
          const blob = new Blob([xmlText], { type: "text/xml;charset=utf-8" });
          const file = new File([blob], fileName, { type: "text/xml" });

          const dataTransfer = new DataTransfer();
          dataTransfer.items.add(file);

          // 1. Gán files trực tiếp cho input
          fileInput.files = dataTransfer.files;

          // 2. Kích hoạt trực tiếp React props (nếu có __reactProps$)
          const reactPropsKey = Object.keys(fileInput).find(k => k.startsWith('__reactProps$') || k.startsWith('__reactEventHandlers$'));
          if (reactPropsKey && fileInput[reactPropsKey] && typeof fileInput[reactPropsKey].onChange === 'function') {
            try {
              fileInput[reactPropsKey].onChange({ target: fileInput });
            } catch (errProps) {
              console.warn("React props call:", errProps);
            }
          }

          // 3. Kích hoạt sự kiện HTML DOM chuẩn (input và change)
          fileInput.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
          fileInput.dispatchEvent(new Event("change", { bubbles: true, composed: true }));

          // 4. Bắn sự kiện Drop vào dropZone và parent
          const targets = [dropZone, fileInput.parentElement, document.body].filter(Boolean);
          for (const target of targets) {
            try {
              const pPropsKey = Object.keys(target).find(k => k.startsWith('__reactProps$') || k.startsWith('__reactEventHandlers$'));
              if (pPropsKey && target[pPropsKey] && typeof target[pPropsKey].onDrop === 'function') {
                target[pPropsKey].onDrop({
                  dataTransfer: dataTransfer,
                  preventDefault: () => {},
                  stopPropagation: () => {}
                });
              }
              target.dispatchEvent(
                new DragEvent("drop", {
                  bubbles: true,
                  cancelable: true,
                  composed: true,
                  dataTransfer: dataTransfer
                })
              );
            } catch (dropErr) {
              // ignore
            }
          }

          console.log("✓ AutoXmlViewer: Đã tự động nạp hóa đơn thành công:", fileName);

          // Dọn dẹp URL sạch sẽ sau khi đã nạp
          setTimeout(() => {
            try {
              if (window.location.hash.includes("auto_xml")) {
                window.history.replaceState(null, "", window.location.pathname + "#/");
              } else if (window.location.search.includes("auto_xml")) {
                window.history.replaceState(null, "", window.location.pathname);
              }
            } catch (e) {}
          }, 1000);

        } catch (e) {
          console.error("Lỗi khi nạp file vào trang web:", e);
        }
      } else if (attempts >= maxAttempts) {
        clearInterval(timer);
        console.warn("AutoXmlViewer: Hết thời gian chờ khung upload XML");
      }
    }, 200);
  }

  // LUỒNG 1: KIỂM TRA THAM SỐ TRÊN URL (?auto_xml=... hoặc #/?auto_xml=...)
  function checkUrlParam() {
    const currentUrl = window.location.href;
    const autoXmlIdx = currentUrl.indexOf("auto_xml=");
    if (autoXmlIdx !== -1) {
      try {
        const rawQuery = currentUrl.substring(autoXmlIdx);
        const params = new URLSearchParams(rawQuery);
        const base64Data = params.get("auto_xml");
        const fileName = decodeURIComponent(params.get("file_name") || "hoadon.xml");

        if (base64Data) {
          // Xử lý trường hợp URLSearchParams chuyển dấu + thành khoảng trắng
          const cleanBase64 = base64Data.replace(/ /g, "+");
          const binaryStr = atob(cleanBase64);
          const bytes = new Uint8Array(binaryStr.length);
          for (let i = 0; i < binaryStr.length; i++) {
            bytes[i] = binaryStr.charCodeAt(i);
          }
          const xmlText = new TextDecoder("utf-8").decode(bytes);
          processXmlAndUpload(xmlText, fileName);
          return true;
        }
      } catch (e) {
        console.error("Lỗi giải mã Base64 XML từ URL:", e);
      }
    }
    return false;
  }

  // Thực thi kiểm tra URL
  if (!checkUrlParam()) {
    // Nếu URL chưa có, lắng nghe thay đổi hash (nếu SPA điều hướng muộn)
    window.addEventListener("hashchange", () => checkUrlParam(), { once: true });
  }

  // LUỒNG 2: KIỂM TRA PENDING DATA TỪ STORAGE (TƯƠNG THÍCH BẢN CŨ)
  if (typeof chrome !== "undefined" && chrome.storage && chrome.storage.local) {
    chrome.storage.local.get(["pendingXmlData"], function (res) {
      if (!res || !res.pendingXmlData) return;

      const { content, name, time } = res.pendingXmlData;
      if (Date.now() - time > 60000) {
        chrome.storage.local.remove(["pendingXmlData"]);
        return;
      }

      processXmlAndUpload(content, name);
      chrome.storage.local.remove(["pendingXmlData"]);
    });
  }
})();
