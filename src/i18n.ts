export function isEn(lang: string | undefined): boolean {
  return (lang || "vi").toLowerCase().startsWith("en");
}

export function getUiStrings(lang: string | undefined) {
  const en = isEn(lang);
  return {
    en,
    // TopBar & Navigation
    phaseInGame: en ? "IN GAME" : "TRONG TRẬN",
    phaseChampSelect: en ? "BAN / PICK" : "CẤM / CHỌN",
    phaseLoading: en ? "LOADING · PREP" : "TẢI TRẬN · CHUẨN BỊ",
    phaseWaiting: en ? "AUTO WATCHING" : "TỰ ĐỘNG CHỜ TRẬN",
    phaseEnded: en ? "MATCH ENDED" : "TRẬN ĐÃ KẾT THÚC",
    phaseIdle: en ? "PAUSED" : "ĐÃ TẠM DỪNG",
    tabWaiting: en ? "PRESS TAB..." : "CHỜ BẤM TAB...",
    autoEnable: en ? "Enable Auto" : "Bật Tự Động",
    autoOn: en ? "Auto: ON" : "Auto: Bật",
    askTab: en ? "Ask TAB" : "Xin TAB",
    stratNow: en ? "Strat Now" : "Strat Ngay",
    overlay: "Overlay",
    tabLiveStrat: en ? "Live Strat & Goals" : "Live Strat & Mục tiêu",
    tabPlayers: en ? "Players & Items" : "Players & Trang bị",
    tabOverview: en ? "Overview & Insight" : "Overview & Insight",
    // HeroStatusCard
    respawn: en ? "RESPAWN" : "HỒI SINH",
    health: en ? "Health" : "Sinh lực",
    noItemsYet: en ? "No items purchased yet" : "Chưa mua trang bị",
    waitingApi: en ? "Waiting for Summoner's Rift" : "Đang chờ kết nối Summoner's Rift",
    minimapTitle: en ? "Minimap 1/4 Radar" : "Minimap 1/4 Radar",
    snapBtn: en ? "Snap" : "Chụp",
    minimapEmpty: en
      ? "Bottom-right 1/4 capture appears when in game or on Snap"
      : "Ảnh 1/4 góc dưới phải sẽ hiển thị khi vào trận hoặc bấm Chụp",
    // StratFeed
    goalsTitle: en ? "Tactical Objectives" : "Mục tiêu chiến thuật",
    filterAll: en ? "All" : "Tất cả",
    filterPending: en ? "Pending" : "Chưa làm",
    filterCompleted: en ? "Completed" : "Làm được",
    filterFailed: en ? "Failed" : "Không đạt",
    goalsEmpty: en
      ? "Tactical objectives (sorted by importance) will appear once the match starts."
      : "Các mục tiêu chiến thuật (tự động sắp xếp theo độ quan trọng) sẽ xuất hiện khi trận đấu bắt đầu.",
    imp5: en ? "★5 CRITICAL" : "★5 KHẨN CẤP",
    imp4: en ? "★4 OPPORTUNITY" : "★4 CƠ HỘI",
    imp3: en ? "★3 IMPORTANT" : "★3 QUAN TRỌNG",
    imp2: en ? "★2 STANDARD" : "★2 THƯỜNG",
    imp1: en ? "★1 MINOR" : "★1 NHẸ",
    statusCompleted: en ? "COMPLETED" : "LÀM ĐƯỢC",
    statusFailed: en ? "FAILED" : "KHÔNG ĐẠT",
    statusPending: en ? "PENDING" : "CHƯA LÀM",
    resultLabel: en ? "Result:" : "Kết quả:",
    // TeamPanel
    blueTeam: en ? "Blue Team · Allies" : "Đội Xanh · Đồng minh (Allies)",
    redTeam: en ? "Red Team · Enemies" : "Đội Đỏ · Đối thủ (Enemies)",
    champsCount: en ? "champs" : "tướng",
    noMatchData: en
      ? "Waiting for match data (Live Client API 127.0.0.1:2999)"
      : "Chưa có dữ liệu trận đấu (Live Client API 127.0.0.1:2999)",
    // EventTimeline
    eventFeedTitle: en ? "Event Feed & TAB" : "Nhật ký sự kiện & TAB",
    eventsUnit: en ? "events" : "sự kiện",
    tabBoardLabel: en ? "TAB Scoreboard" : "Bảng điểm TAB",
    noEventsYet: en
      ? "No events tracked in this match yet"
      : "Chưa có sự kiện nào trong trận đấu",
    // MatchOverview
    waitingEndTitle: en ? "Waiting for Match End" : "Chờ kết thúc trận đấu",
    waitingEndDesc: en
      ? "Overview & AI Deep Insight will appear automatically here as soon as the match ends."
      : "Màn hình Overview & AI Insight chuyên sâu sẽ tự động hiển thị tại đây ngay khi trận đấu kết thúc.",
    gradeLabel: en ? "GRADE" : "HẠNG",
    reanalyze: en ? "Re-analyze" : "Phân tích lại",
    generatedAt: en ? "Generated at" : "Tạo lúc",
    csLabel: en ? "Creep Score (CS)" : "Chỉ số lính (CS)",
    kpLabel: en ? "Kill Participation" : "Tham gia hạ gục",
    goldLabel: en ? "Unspent Gold" : "Vàng dư cuối trận",
    coachGoalsLabel: en ? "Coach Goals" : "Mục tiêu Coach",
    doneShort: en ? "done" : "làm được",
    aiInsightTitle: en ? "Deep Analysis (AI Insight)" : "Phân tích chuyên sâu (AI Insight)",
    insightReady: en ? "Ready" : "Hoàn tất",
    insightGenerating: en
      ? "Analyzing full match scoreboard, timeline, objectives, events & goals using"
      : "Đang tổng hợp toàn bộ dữ liệu trận & diễn biến bằng",
    insightErrorPrefix: en ? "Failed to generate AI Insight:" : "Không tạo được AI Insight:",
    retry: en ? "Retry" : "Thử lại",
    strengthsTitle: en ? "Strengths" : "Điểm làm tốt",
    mistakesTitle: en ? "Mistakes & Turning Points" : "Sai lầm & Bước ngoặt",
    goalEvalTitle: en ? "Objective Execution" : "Đánh giá thực hiện mục tiêu",
    itemEvalTitle: en ? "Itemization Review" : "Đánh giá lên đồ",
    nextGameTitle: en ? "Next Match Priorities" : "Kế hoạch ưu tiên cho trận sau",
    goalsScorecardTitle: en ? "Tactical Goals Summary" : "Tổng hợp mục tiêu chiến thuật",
    objectivesTimelineTitle: en
      ? "Major Objectives & Minute Timeline"
      : "Mục tiêu lớn & Tiến trình từng phút",
    eventsChronologyTitle: en ? "Match Events Log" : "Diễn biến trận đấu",
    // Overlay & Build Path
    dragToMove: en ? "DRAG TO MOVE" : "KÉO ĐỂ DI CHUYỂN",
    lockOverlayBtn: en ? "Lock" : "Khóa",
    resetPosBtn: en ? "Reset" : "Mặc định",
    moveOverlayLabel: en ? "Move" : "Di chuyển",
    lockOverlayLabel: en ? "Lock" : "Khóa lại",
    overlayTabTooltip: en
      ? "Preview / Pin Overlay (auto-shows while holding TAB in-game)"
      : "Xem trước / Ghim Overlay (mặc định tự hiện khi giữ TAB trong trận)",
    buildPathTitle: en ? "RECOMMENDED BUILD PATH" : "LỘ TRÌNH LÊN ĐỒ",
    nextItemBadge: en ? "NEXT" : "TIẾP",
    ownedItemBadge: en ? "OWNED" : "ĐÃ CÓ",
    questsTitle: en ? "TOP QUESTS" : "MỤC TIÊU HÀNG ĐẦU",
    pressTabOverlay: en ? "PRESS TAB FOR COACH (5s)" : "BẤM TAB GIÙM COACH (5s)",
    overlayWatching: en ? "LC · COACHING MATCH" : "LC · ĐANG THEO DÕI TRẬN",
    overlayReady: en ? "LC OVERLAY READY" : "LC OVERLAY SẴN SÀNG",
    switchBorderlessShort: en
      ? "Switch LoL to Borderless"
      : "Chuyển LoL sang Borderless",
    // Voice Push-to-Talk
    sectionVoice: en
      ? "Voice Chat with Coach (Push-to-Talk)"
      : "Đàm thoại với Coach (Push-to-Talk)",
    enableVoice: en ? "Enable Voice Chat (PTT)" : "Bật nói chuyện với Coach (PTT)",
    pttKeyLabel: en ? "Push-to-Talk Keybind" : "Phím giữ để nói (PTT)",
    pressKeyToBind: en
      ? "Press any key or mouse button... (Esc to cancel)"
      : "Nhấn phím hoặc nút chuột bất kỳ... (Esc hủy)",
    clickToBind: en ? "Click to bind" : "Nhấn để gán phím",
    voiceRecording: en ? "Listening..." : "Đang nghe...",
    voiceThinking: en ? "Coach replying..." : "Coach đang trả lời...",
    youSaidLabel: en ? "You" : "Bạn",
    // Settings
    settingsTitle: en ? "Hextech Coach Settings" : "Cài đặt Hextech Coach",
    sectionLanguages: en ? "Language Settings" : "Cài đặt Ngôn ngữ",
    uiLangLabel: en ? "App & Coach Text Language" : "Ngôn ngữ giao diện & phân tích (UI)",
    gameLangLabel: en ? "In-Game Terms (Items, Spells, Objectives)" : "Ngôn ngữ In-Game (Vật phẩm, chiêu, mục tiêu)",
    gameLangAuto: en ? "Auto-detect from LoL" : "Tự động theo LoL",
    detectedBadge: en ? "Detected:" : "Đang phát hiện:",
    ttsLangLabel: en ? "TTS Spoken Language" : "Ngôn ngữ giọng đọc (TTS)",
    ttsVoiceLabel: en ? "TTS Voice / Engine" : "Giọng đọc (Voice / Engine)",
    ttsSpeedLabel: en ? "TTS Speed" : "Tốc độ đọc",
    sectionModels: en ? "AI Models (Antigravity)" : "Mô hình AI (Antigravity)",
    refreshModelsBtn: en ? "Refresh" : "Tải lại",
    modelsLoadedCount: en ? "models" : "model",
    stratModelLabel: en
      ? "Live Strat, Loading Prep & Voice"
      : "Chiến thuật trận, Loading Prep & Voice",
    visionModelLabel: en
      ? "Vision (Minimap 1/4 & TAB)"
      : "Thị giác (Minimap 1/4 & TAB)",
    champSelectModelLabel: en
      ? "Ban / Pick Draft Coach"
      : "Coach Cấm / Chọn (Ban/Pick)",
    insightModelLabel: en
      ? "Post-Match Deep AI Insight"
      : "Phân tích chuyên sâu sau trận",
    enableTts: en ? "Enable TTS (No Beeps)" : "Bật TTS (Không Bíp)",
    enableVision: en ? "Minimap 1/4 + TAB Vision" : "Minimap 1/4 + TAB Vision",
    enableOverlay: en ? "In-Game Overlay" : "Overlay trong game",
    enableOverlayPeek: en
      ? "Auto-peek overlay on new quest (off = TAB only)"
      : "Tự hiện overlay vài giây khi có quest mới (tắt = chỉ xem khi giữ TAB)",
    // Champ Select Coach
    champSelectTitle: en ? "LIVE BAN / PICK COACH" : "COACH CẤM / CHỌN TRỰC TIẾP",
    yourTurnBan: en ? "YOUR TURN: BAN" : "LƯỢT BẠN: CẤM TƯỚNG",
    yourTurnPick: en ? "YOUR TURN: PICK" : "LƯỢT BẠN: CHỌN TƯỚNG",
    suggestedPicksTitle: en ? "Recommended Picks" : "Gợi ý chọn tướng",
    suggestedBansTitle: en ? "Priority Bans" : "Nên cấm (Ban)",
    swapStrategyTitle: en
      ? "Pick Order / Lane Swap Strategy"
      : "Chiến thuật Đổi lượt / Đổi lane",
    compAnalysisTitle: en ? "Team Comp & Win Condition" : "Phân tích đội hình & Điều kiện thắng",
    allyDraft: en ? "Allies" : "Đội hình bạn",
    enemyDraft: en ? "Enemies" : "Đội hình địch",
    bansLabel: en ? "Bans" : "Lượt cấm",
    analyzingDraft: en
      ? "Analyzing draft picks, bans & swap options..."
      : "Đang phân tích đội hình cấm chọn & gợi ý đổi lane/tướng...",
    cancel: en ? "Cancel" : "Hủy",
    save: en ? "Save Settings" : "Lưu cài đặt",
  };
}
