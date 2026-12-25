# MasterHub 使用者快速上手

不必先買硬體，也不必安裝開發工具。先用虛擬積木熟悉畫面，再決定是否連接實體裝置。本指南適用 Windows x64 免安裝包。

## 三步開始

1. 從本專案 [Releases](https://github.com/b22779200/masterhub-rs/releases) 下載 Windows ZIP 與 `SHA256SUMS.txt`。在下載資料夾的 PowerShell 執行以下指令，確認顯示的雜湊與校驗檔相同，再將 ZIP **完整解壓**到自己的資料夾；不要在 ZIP 內直接執行。

   ```powershell
   Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

2. 在解壓後的資料夾空白處開啟 PowerShell，貼上以下指令。它會以普通使用者身分啟動，準備好後自動開啟瀏覽器，通常數秒，最多 30 秒。

   ```powershell
   powershell -NoProfile -File .\scripts\start-masterhub.ps1
   ```

3. 點圖上的一顆按鍵或旋鈕，選一個想做的動作，看到「已自動存好」就完成了。想看效果，切到上方的「試按看看」。

關閉網頁後，背景引擎仍在運作。啟動視窗會顯示 PID（這次執行的編號）及停止指令。建議用系統匣模式啟動，在圖示選單按「結束」正常退出：

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Tray
```

同一次登入只會執行一份 MasterHub。已在執行時再跑一次啟動指令，會直接打開原本的控制台，不會多開一份。想換成另一種模式，請先從系統匣選「結束」，再重新啟動。無系統匣時，可使用啟動器顯示的 `taskkill /PID <PID>`，將 `<PID>` 換成該次數字。它會正常結束：設定已存好，按住的按鍵會放開，積木也會還給內建模式。不要加 `/F`，那是強制停止，只在無法正常退出時使用。

## 認識畫面

- **改設定／試按看看**：圖上方的大開關。改設定時，點一顆只會打開它的設定；試按時可以直接按、轉、推，結果依你的設定模擬，只在網頁裡發生，不會執行動作，也不會寫入裝置。按 Esc 離開。
- **簡易／進階**：右上角切換。簡易只留常用的；連線、分享、診斷、一次做好幾件事都在進階。
- **復原**：改錯、清空、刪除一組或匯入後都能按。關掉或重新整理網頁後，就不能再復原之前的步驟。
- **現成的一組**：日常、直播、開會，會換掉目前這組的 15 顆鍵，可以復原。
- **按鍵組**：可以有好幾組按鍵。在「跟著程式換」填入程式檔名，打開那個程式就自動換過去。

圖上的圖示和名字會自動出現在 15 鍵螢幕上，見[把圖示放到積木螢幕](#把圖示放到積木螢幕)。燈色只是示意。

### 讓圖和桌上的一樣

控制台會自動偵測接了哪些模組、裝在底座的哪裡、朝哪個方向，插拔或移動後幾秒內就會更新，不用自己排，也不用重新整理。底座改成直放或橫放時也會跟著轉。偵測的結果和桌上不同時，或想先看看還沒接上的模組，可以自己排；自己排的位置會保留到那個模組真的被移動為止。想照偵測結果重來，到「排模組位置」按「照實際位置重排」。虛擬體驗沒有真的底座，新模組會放到空位。

- **拖拉**：改設定時，直接拖底座上的模組換位置，拖出底座就是拿下來。旁邊的模組可以拖上底座。拖的時候，底座上會亮出接口對得上的位置：實心亮點是空位，空心圈是已經有模組、可以交換的位置。
- **點選**：點旁邊的模組，再點底座上的亮點。
- **轉方向**：到「排模組位置」按「轉方向」，或按圖上模組右下角的轉圈按鈕。只會轉到裝得上的方向；原位接不上時，會移到最近的空位並告訴你。
- **鍵盤**：在旁邊的模組上按 Enter，用方向鍵選位置，再按 Enter 放下，按 Esc 取消。已在底座上的，到「排模組位置」選它，按 Enter 換位置，按 R 轉方向，按 Delete 拿下來。選位置時也可以按 R。

一個底座放不下全部的模組。位置被擋住時，畫面會說明原因，並問你要不要交換。底座可以選橫放或直放；切換時模組會跟著底座一起轉。

模組要接口對得上才裝得上，所以不是每一格、每個方向都能放。接口位置來自 cmh-sdk 的資料，和你的底座不一樣時以真的為準。畫面只開放完全在底座裡面的位置；真的模組伸出邊緣時，會先畫在最近的位置並告訴你。旋鈕、滾輪和推桿的編號跟著模組走，轉方向後編號和設定都不變。

還沒接上的模組也能放上來，會標示「只是預覽」，一樣可以改設定和試按。偵測失敗時會標示「無法確認」，不代表沒有接上。位置只記在這個瀏覽器裡，不會寫進設定檔。

## 接上實體積木

先儲存工作並退出原廠控制程式，接上裝置，再執行：

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray
```

15 鍵面板與螢幕旋鈕要由本引擎接手後才會回報按鍵。接手時**面板畫面會先變黑，這是正常的**，幾秒內會自動出現每顆按鍵的圖示。從系統匣結束時會還給積木的內建模式；如果程式被強制關閉、面板停在黑畫面，請重新插拔底座的 USB。少接幾種積木沒有關係，接上或拔下時會自動更新。原廠軟體執行時，本引擎不會碰積木。

實體模式會真的執行動作，請先用無風險的按鍵測試；編輯時可在「進階 → 電腦與引擎」打開「編輯保護」。

在真的裝置上試過的：15 鍵面板的按鍵與圖片、三旋鈕的旋轉與按壓、雙滾輪的滾動、五推桿的位置。三旋鈕的位置也已確認。螢幕旋鈕的旋轉、按壓、圖片與亮度，以及底座平放時自動偵測的位置和方向也已通過。還沒確認的：底座直放。不同韌體可能不一樣，請勿視為原廠完整替代品。退出本引擎後才能切回原廠軟體。一般操作不要求系統管理員權限，也不會自動提權。

## 切換耳機與喇叭、調整指定的聲音

選一顆按鍵，在「聲音」選擇動作：

- **換耳機或喇叭**：選好裝置，按「用這個」。一顆按鍵固定換到一個裝置，想在耳機與喇叭之間來回，請用兩顆按鍵各選一個。
- **大聲一點、小聲一點、調整指定的音量**：可以改成調整電腦、麥克風、目前使用中視窗的程式、指定的程式，或某一個耳機、喇叭、麥克風，再選調大、調小、固定音量或靜音。指定程式時只填檔名，例如 `Spotify.exe`。

剛接上的裝置沒有出現時，按「重新整理裝置清單」。兩個裝置名稱相同時無法分辨，選單會停用它們，請先到 Windows 的聲音設定改名。虛擬模式顯示的是示範裝置，不會改動電腦的聲音。

### 旋鈕和滾輪：每個方向做不同的事

點一顆旋鈕，右邊會出現「右轉」「左轉」「按下」，各自選一個動作；滾輪是「往上滾」和「往下滾」。只想調音量的話，按「整顆用來調音量」一次設好：右轉變大聲、左轉變小聲、按下靜音。把「大聲一點」或「小聲一點」拖到旋鈕上也是一樣。

以前設定的旋鈕不用重設：調大或調小音量的，現在右轉一律變大聲、左轉一律變小聲；其他動作維持每個方向都做同一件事，直到你分開設定。一顆旋鈕只有一個名字和一張平常顯示的圖。

### 旋鈕和推桿的燈光

點一顆旋鈕或推桿，在「燈光」選：

- **不指定**：不去管它，燈照模組自己的方式亮，剛接上電時通常就是七彩變化。
- **固定一色、呼吸**：再選一個顏色，或用最後那格自己調。
- **慢慢變色、七彩**：顏色由模組自己輪流變。
- **關燈**。

每一組按鍵可以有自己的燈光，也可以讓整個模組都一樣。設定不會存進模組，由 MasterHub 在接上時重新設定；關掉程式後會停在最後的樣子，拔掉再接上才恢復原樣。

### 推桿

點一根推桿，選它管什麼：電腦的聲音、麥克風、某一個程式的聲音，或電腦螢幕亮度。推到哪裡就是多少，五根可以各管一個程式。程式要正在發出聲音才調得到。選其他動作（例如播放）時，推一次只做一次。

### 螢幕旋鈕平常顯示什麼

點螢幕旋鈕，最上面的「平常顯示什麼？」可以選動作的圖示、自己的圖片、時鐘、目前音量、CPU 和 GPU 的溫度或使用率、記憶體用量。每一組按鍵可以不同，也可以按「每一組按鍵都這樣顯示」。調音量或亮度時會直接顯示數字，停手 1.5 秒就回來；替那個動作選了自己的圖片時，改成顯示那張圖。

CPU 溫度讀的是 Windows 提供的主機板溫度區，不是每個核心；顯示卡只讀得到 NVIDIA 的。讀不到就顯示「--」。

### 打開程式

替按鍵選「打開程式」，從清單找開始功能表裡的程式，或貼上程式、檔案、資料夾的完整路徑。匯入別人的設定時，這種按鍵要你同意才會執行。

### 螢幕亮度

首頁的「螢幕亮度」可以調 15 鍵螢幕、螢幕旋鈕，以及太久沒用時多久變暗、暗到多少。碰任何一顆就會亮回來，那一下也照樣有作用。同一頁也能調電腦的螢幕，所有螢幕一起調；外接螢幕要支援 DDC/CI（有些要先在螢幕選單裡打開）。旋鈕、滾輪、推桿和按鍵也能調電腦螢幕亮度。

按鍵記住的是裝置名稱，匯出設定檔時會一起帶出去。名稱含有你的姓名時（例如「某某的耳機」），分享前請先改名或移除該按鍵；別人的電腦沒有同名裝置時，也需要重新選擇。

## 把圖示放到積木螢幕

15 鍵螢幕和螢幕旋鈕會自動顯示圖示和名字，和網頁上的裝置圖一樣。改設定、改名字或換按鍵組後，幾秒內會自己更新，不用另外按送出。模組轉了方向裝，圖也會自動轉正。沒有設定的按鍵是乾淨的深色底。

想用自己的圖：選一顆鍵或螢幕旋鈕，在「按鍵上的圖」按「選自己的圖片」。

- PNG、JPG、WebP、GIF、BMP 都可以，任何尺寸，最大 20 MB。照片會自動轉正，不會變形。
- 「填滿裁切」讓圖占滿整顆鍵，超出的部分裁掉；「完整放入」會看到整張圖，空的地方補底色。
- 在圖上拖曳可以移動，滾輪可以縮放。鍵盤也行：方向鍵移動，＋、－縮放。
- 圖上會有「顯示的名字」。不想要的話，取消勾選「在按鍵的圖上顯示名字」。預設圖示也能這樣設定。
- 調整後會自動保存並送到螢幕。想改回來，按「換回預設圖示」。
- 會動的圖只用第一張畫面。透明的地方會補上底色。整面要放影片，請用下面的「十五屏拼圖牆」。
- 螢幕旋鈕右轉、左轉、按下時，會換成那個動作的圖示，停 1.5 秒再回到平常的圖。想換成自己的圖，先選動作，再按「右轉的時候」（或左轉、按下）選圖片。

請注意：

- 畫面寫「已送出」，表示電腦已把圖送出去。積木不會回報有沒有真的顯示，請看裝置確認。
- 送不出去時會自動再試幾次，還是不行就會寫「送不出去」，確認接線後可以按「再送一次」。
- 關掉網頁、重新啟動 MasterHub、拔掉再接上，或從暫停恢復後，圖都會自己回來。
- 圖片存在這台電腦的設定資料夾。匯出設定檔不會包含圖片，朋友匯入後看到的是預設圖示。
- 螢幕旋鈕是圓的，圖片的四個角會被切掉。裁切時看到的圓形就是它顯示的範圍。

## 十五屏拼圖牆

首頁的「十五屏拼圖牆」可以把一張圖或一段影片拼滿 15 個按鍵螢幕。選檔案後會自動置中裁好，也可以拖曳、縮放、改成完整放入，再按「放到 15 個螢幕」。

- 最多放 8 面。可以設定多久換下一面，也可以讓某一面只在某一組按鍵時播；那一組沒有專屬的，就播「每一組都播」的。
- 按任一顆鍵就回到按鍵圖示。**第一下只叫回圖示，不執行動作**，再按一次才執行。旋鈕、滾輪、推桿不受影響。
- 停手 30 秒後會自動再播，時間可以改，也可以選「不要自動」。改按鍵設定時也會先回到圖示。
- 影片最長 30 秒、沒有聲音，會一直重複。每秒可選 10、15 或 20 張，一般用 15 張就好，張數越多電腦要多做一點事；以前放的影片要重新選一次檔案才會變順。太長的影片可以選從哪裡開始。
- 瀏覽器讀不了的影片（WMV、AVI 等）會自動交給 Windows 轉換，只取前 5 分鐘，檔案最大 1 GB，暫存檔用完就刪。Windows 也沒有解碼器的影片轉不了，畫面會說明。
- 每個螢幕只有 72 × 72 點，鍵與鍵之間的縫也會遮掉一點畫面，細小的字會看不清楚。
- 影片由電腦一直送，所以電腦睡眠或 MasterHub 關掉時就不會動。連續播放很多小時還沒有測過。
- 模組後來轉了方向，要重新選一次檔案。
- 開著「編輯保護」或「暫停控制」時，按鍵叫不回圖示，請在網頁按「回到按鍵圖示」。

## 看音量有沒有變

按鍵或旋鈕調整電腦的聲音時，會出現 Windows 的音量條。這些情況不會出現，但音量一樣會照設定改：

- 電腦目前是靜音。調整後仍然維持靜音。
- 設定成固定音量，而音量本來就是那個數字。
- 正按著 Ctrl、Shift、Alt 或 Windows 鍵。
- 調整的是某個程式或麥克風，Windows 本來就不會顯示。

網頁開著時，裝置圖下方會寫剛才收到哪個按鍵或旋鈕、做了什麼，以及目前的音量。

## 錄製按鍵巨集

1. 切到「進階」，選一顆按鍵，再選「一次做好幾件事」。原本的動作會變成第一步。
2. 按「開始錄製」，直接在鍵盤上照順序按一遍，例如 Ctrl+Shift+M，停一下，再按另一個鍵。
3. 按「停止錄製並儲存」。每一步與中間停頓的毫秒數都會列出來，可以修改、移動或移除，修改後自動儲存。

錄製時，按鍵不會觸發控制台的功能；切換到別的視窗會自動停止並儲存已錄到的部分。請注意：

- Ctrl+W、Ctrl+T、Ctrl+N、Alt+Tab、Alt+F4、Windows 鍵與 PrintScreen 等，會由瀏覽器或 Windows 先收走，無法錄製，也可能真的關閉分頁。需要它們時，請改加「自己指定快捷鍵」，自己輸入按鍵名稱。
- 可以錄英文字母、數字列、F1–F24、方向鍵與常用編輯鍵；標點符號與右側數字鍵盤目前不支援，會提示已略過。
- 只記錄按鍵的順序與間隔，不記錄按住多久。一次最多 256 組按鍵，等待合計最多五分鐘。
- 巨集會以文字存在設定檔裡，**請不要錄製密碼**。

## 開機自動啟動

在「進階 → 電腦與引擎」打開「登入電腦後自動準備好按鍵」。下次登入時，MasterHub 會以實機模式在背景啟動，不會留下黑色視窗；操作與結束都用右下角的系統匣圖示。這項設定預設關閉，不需要系統管理員權限。

更新程式或搬移資料夾後，開關會提醒你重新打開一次。在工作管理員的「啟動應用程式」停用它時，Windows 不會通知 MasterHub，控制台仍會顯示已開啟。

## 安全使用社群設定檔

向可信任來源取得本程式支援的 JSON 設定檔（小於 256 KB）。到「進階 → 分享與備份」，先用「匯出乾淨設定檔」備份自己的配置，再按「安全匯入設定檔」選擇檔案。

畫面會列出安全按鍵、需確認的動作與無法使用的項目。第一次建議選「僅匯入安全按鍵」。出現開啟程式、命令或控制其他軟體的動作時，只有看懂並信任內容才選「全部確認匯入」。不確定就關閉視窗；選檔本身不會讓設定生效。檢查結果有效十分鐘，逾時請重新選檔。

匯入會新增按鍵組，同名的會改名避免覆蓋，原本的都保留。分享只用「匯出乾淨設定檔」，不要傳整個本機資料夾、OBS 密碼、Discord 或 Streamlabs 權杖、私人檔案路徑、裝置序號或含個資的截圖。乾淨匯出可能省略不能分享的動作，收件者需自己補上。

## 第三方外掛安全預覽

拿到別人做的外掛時，可以先看看它想要哪些權限。打開外掛的清單檔（JSON），把全部內容貼到「進階 → 檢查外掛清單」，按「檢查這份清單」。

畫面會列出外掛名稱、動作數量、要求的權限，以及是否屬於高風險。能使用網路、啟動程式、讀取或寫入檔案的外掛都算高風險。格式不對、想存取其他資料夾，或隱瞞風險的清單會被擋下。

這裡只檢查文字，不會下載、安裝或執行外掛；MasterHub 目前也還不能執行外掛。清單是作者自己寫的，**通過檢查不代表外掛安全**，請只使用可信任的來源。

## 連接這台電腦的 OBS

在 OBS 的「工具 → WebSocket 伺服器設定」開啟伺服器並啟用密碼。使用支援 WebSocket v5 的 OBS，記下顯示的連接埠（通常是 `4455`）與密碼；不用開放路由器或防火牆外部存取。

在「進階 → 連線服務」的「OBS 本機連線設定」填入相同連接埠與密碼，按「保存並連線」，稍候按「查看連線狀態」。顯示已連接後，選一顆按鍵並指定 OBS 動作；切換場景或靜音時，請填寫與 OBS 完全相同的場景或聲音來源名稱。

虛擬模式只模擬按鍵動作；實際操作 OBS 請使用實體模式，先以測試場景驗證。OBS 的連接埠與控制台的 `17890` 是不同設定。

密碼存於這個 Windows 帳號的憑證保管庫，與分享設定分離。密碼欄留白會保留原密碼；移除時勾選「清除已保存的密碼」再保存。只連接本機 `127.0.0.1`，不能填遠端主機。

## 連接這台電腦的 Streamlabs Desktop

1. 開啟 Streamlabs Desktop。
2. 在「進階 → 連線服務」的「Streamlabs 本機連線設定」直接按「保存並連線」。通常不需要權杖，欄位留空即可。
3. 顯示已連接後，選一顆按鍵並指定 Streamlabs 動作：切換場景、開始／停止直播、開始／停止錄影、來源靜音。場景與聲音來源的名稱要與 Streamlabs 裡完全相同。

Streamlabs 之後才開啟，或中途關閉，MasterHub 會每 10 秒自動再試。不想使用時按「停止連線」。

## 連接這台電腦的 Discord

Discord 把語音控制限制得很嚴，請先看這段再決定要不要設定：

- 需要你自己在 Discord 開發者網站建立的應用程式編號，以及有 `rpc`、`rpc.voice.read`、`rpc.voice.write` 三項授權的權杖。MasterHub 不會代為取得權杖。
- 只有 Discord 核准的夥伴能提供給所有人使用。未核准的應用程式，只有加入它測試名單的帳號能用。
- 權杖會過期。過期後控制台會顯示 Discord 不接受這組權杖，需要換一組再保存。

準備好後，在「進階 → 連線服務」的「Discord 語音連線設定」填入應用程式編號與權杖，按「保存並連線」。連接後可以指定麥克風靜音、拒聽與切換語音模式（按鍵發話或語音感應）。

**沒有權杖時的替代做法：** 在 Discord 的「使用者設定 → 按鍵綁定」為靜音或拒聽設一組快捷鍵，再到 MasterHub 為按鍵選「自己指定快捷鍵」，填入同一組按鍵。這個做法不需要連線設定。

兩種連線都只使用這台電腦上的程式，權杖存於 Windows 憑證保管庫，不會寫進設定檔或匯出檔，控制台也不會再顯示內容。虛擬模式只模擬按鍵動作；實際操作請使用實體模式。這兩項連線目前以模擬程式測試，尚未用真正的 Discord 與 Streamlabs 驗證，歡迎去識別化後回報結果。

## 設定與故障排除

設定位於 `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`，預設虛擬模式為 `virtual-17890`。換模式或連接埠會使用不同設定，並非遺失；搬移按鍵配置請用乾淨匯出／匯入。備份私人設定前先退出引擎，不要公開本機連線資料。

| 狀況 | 處理方式 |
| --- | --- |
| 啟動時顯示已經在執行 | 這是正常的，腳本會打開原本的控制台。要重新啟動或換模式，先從系統匣選「結束」。確定要同時開兩份時才加上 `-AllowMultipleInstances`，並用 `-Port` 指定不同連接埠。 |
| 找不到引擎 | 確認完整解壓，`hub-daemon.exe` 與 `scripts` 並列，未被隔離。重新核對來源及雜湊，不要停用防毒。 |
| 不允許 PowerShell 腳本 | 確認來源、雜湊與腳本內容後，依組織政策在檔案「內容」視窗解除封鎖。公司禁止腳本時請聯絡管理者，不更改全機政策；也可用下方直接啟動方式。 |
| 連接埠已被使用 | 占用的是別的程式，請改用 `-Port 17891`。啟動器不會擅自開啟不明的服務。 |
| 瀏覽器沒開 | 若已顯示 ready，手動開啟 `http://127.0.0.1:17890`，自訂連接埠時一起更換。 |
| 引擎退出或等候逾時 | 用下方直接指令查看錯誤，不以系統管理員重試。回報版本、模式及去識別化錯誤文字。 |
| OBS 未連接／密碼不符 | 確認 OBS 已開啟、連接埠及密碼相同，再保存並查看狀態；不要將密碼貼到問題回報。 |
| Streamlabs 未連接 | 確認已開啟 Streamlabs Desktop，兩邊都用一般身分執行，不要用系統管理員身分。填過權杖而被拒絕時，勾選「清除已保存的權杖」再保存。 |
| Discord 不接受編號或權杖 | 確認應用程式編號正確、權杖沒有過期且有三項語音授權，登入的帳號也在該應用程式的測試名單內。不能取得時改用快捷鍵。 |
| 網頁顯示引擎沒有在執行 | 重新執行啟動指令，網頁會在十秒內自己接上。最後一步若沒有存到，畫面會提醒你。 |
| 模組位置跑掉 | 位置只記在瀏覽器裡。換瀏覽器、換連接埠或清除瀏覽資料後，需要重新排一次。 |
| 積木沒有實際動作 | 預設是虛擬體驗；實機用 `-Mode native -Tray`。檢查是否暫停、勾選編輯保護或與原廠軟體衝突。控制已提權程式可能受 Windows 限制。 |
| 燈光、顯示或方向異常 | 退出引擎，保留原設定；回報公開型號與韌體版本，不附序號或完整裝置識別路徑。實機支援仍在驗證。 |

不使用腳本時，在解壓後根目錄的 PowerShell 直接執行，並自行開啟瀏覽器。此方式會將設定存於目前資料夾，請確保可寫入：

```powershell
.\hub-daemon.exe --serve --mode virtual --port 17890
```

這會在視窗顯示錯誤，可用 `Ctrl+C` 退出；直接執行時請保留這個視窗，關掉它會一併結束引擎。已有一份 MasterHub 在執行時，第二份會顯示說明後結束。資產目前未簽章；遇到 Windows 提示時，先核對來源與雜湊，並依組織政策決定是否允許；校驗碼不能取代來源信任。

## 進階工具與文件

MasterHub 由 15 個元件組成，一般使用不需要認識它們。想進一步了解時：

- [全部元件一覽](https://github.com/b22779200/masterhub-rs/blob/main/README.md)
- [`hub-probe` 實機擷取指南](https://github.com/b22779200/masterhub-rs/blob/main/docs/HARDWARE_CAPTURE_GUIDE.md)：命令列工具，協助去識別化回報實機資料。它不在免安裝包內，需要從原始碼建置。
- [`hub-plugins` 外掛開發契約](https://github.com/b22779200/masterhub-rs/blob/main/docs/plugin-sdk.md)：外掛清單的格式與規則。
- [本機 API](https://github.com/b22779200/masterhub-rs/blob/main/docs/daemon-ipc.md)：給想自行整合的開發者。

## English quick guide

1. Download the Windows x64 ZIP and `SHA256SUMS.txt` from this project's Releases. Compare `Get-FileHash` output and extract the whole archive.
2. In the extracted folder run `powershell -NoProfile -File .\scripts\start-masterhub.ps1`. The launcher waits for local health before opening your browser. No administrator rights or developer tools are required.
3. Select a control in the picture and choose an action; it is saved when 已自動存好 appears. Switch to 試按看看 to try your settings: that happens only in the page and never runs an action. 進階 holds connections, sharing, diagnostics and multi-step keys. Virtual mode simulates actions. For hardware, close the vendor software and use `-Mode native -Tray`; the key panel turns black when the engine takes over, until you send pictures. A normal exit gives it back; after a forced end, unplug the base and plug it in again. The dial, the faders, the numbering of the three knobs and the places on the base have not been tried on hardware yet.

Use safe import to review community JSON before committing it. Prefer safe-only import; approve external actions only after review and share only clean exports. Enable the local OBS WebSocket v5 server with authentication, enter its port and password in the console, then check status. For Streamlabs Desktop, open it and save the connection; a token is usually not needed. Discord limits voice control to approved partners: others need their own application, an access token with the `rpc`, `rpc.voice.read` and `rpc.voice.write` scopes, and an account on that application's tester list. Without one, bind a shortcut in Discord and use a hotkey action. Neither has been tried with the real apps yet. Windows Credential Manager keeps passwords and tokens separate from shared profiles.

Own icons are not saved. In native mode they can be sent to one key of the M4315 at a time and have to be sent again after a replug or a restart; the dial is preview only until it was tried on hardware. Module positions are remembered only in the browser. Turning a knob either way, or moving a fader anywhere, runs the same action for now. Paste a plugin manifest into 檢查外掛清單 to see the permissions it asks for; nothing is downloaded or run, and passing the check does not make a plugin safe.

Settings live under `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`. Closing the browser leaves the engine running; exit from the tray. Only one copy runs per sign-in: starting the script again opens the console that is already there. Use `-Port 17891` when another program holds the port, and `-AllowMultipleInstances` only to run a second copy on purpose. Starting at sign-in is off until you switch it on in the console, and opens no console window. Follow organization policy for restricted scripts, or run `hub-daemon.exe --serve --mode virtual --port 17890` directly and open the browser yourself. Direct mode saves in the current folder and supports `Ctrl+C`. Never post secrets, serials or personal paths in reports.
