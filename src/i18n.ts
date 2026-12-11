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
    autoEnable: en ? "Enable Auto" : "Bật Tự Động",
    autoOn: en ? "Auto: ON" : "Auto: Bật",
    stratNow: en ? "Macro Hint" : "Gợi ý Macro",
    overlay: "Overlay",
    tabLiveStrat: en ? "Macro Hints & Goals" : "Gợi ý & Mục tiêu Macro",
    tabPlayers: en ? "Players & Items" : "Players & Trang bị",
    tabOverview: en ? "Overview & Insight" : "Overview & Insight",
    // HeroStatusCard & Macro Scope
    respawn: en ? "RESPAWN" : "HỒI SINH",
    health: en ? "Health" : "Sinh lực",
    noItemsYet: en ? "No items purchased yet" : "Chưa mua trang bị",
    waitingApi: en ? "Waiting for Summoner's Rift" : "Đang chờ kết nối Summoner's Rift",
    macroScopeTitle: en ? "Macro Coach Mode" : "Chế độ Macro Coach",
    macroScopeItems: en
      ? [
          "Official Live Client API only (127.0.0.1:2999)",
          "Macro hints & item options only",
          "No gank or cooldown alerts",
          "No skill-key tracking or screen capture",
        ]
      : [
          "Chỉ dùng Live Client API chính thức (127.0.0.1:2999)",
          "Chỉ gợi ý chiến thuật macro & lựa chọn trang bị",
          "Không báo gank hay đếm hồi chiêu",
          "Không theo dõi phím chiêu hay chụp màn hình",
        ],
    // StratFeed
    goalsTitle: en ? "Macro Hints & Goals" : "Gợi ý & Mục tiêu Macro",
    refreshQuestsBtn: en ? "Refresh Quests" : "Làm mới Quest",
    filterAll: en ? "All" : "Tất cả",
    filterPending: en ? "Pending" : "Chưa làm",
    filterCompleted: en ? "Completed" : "Làm được",
    filterFailed: en ? "Failed" : "Không đạt",
    goalsEmpty: en
      ? "Macro hints and strategic options will appear once the match starts."
      : "Các gợi ý và lựa chọn chiến thuật macro sẽ xuất hiện khi trận đấu bắt đầu.",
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
    eventFeedTitle: en ? "Macro Event Log" : "Nhật ký sự kiện Macro",
    eventsUnit: en ? "events" : "sự kiện",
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
    generateReview: en ? "Generate AI Review" : "Tạo AI Review",
    copyPrompt: en ? "Copy Prompt" : "Copy Prompt",
    promptCopied: en ? "Copied!" : "Đã copy!",
    insightIdleDesc: en
      ? "Match overview & full data are ready. Click Generate AI Review to analyze in-app, or Copy Prompt (with full match data) to paste into any AI."
      : "Dữ liệu tổng kết trận đấu đã sẵn sàng. Bấm Tạo AI Review để phân tích ngay trong app, hoặc Copy Prompt (kèm đủ data trận) để dán sang AI khác.",
    generatedAt: en ? "Generated at" : "Tạo lúc",
    csLabel: en ? "Creep Score (CS)" : "Chỉ số lính (CS)",
    kpLabel: en ? "Kill Participation" : "Tham gia hạ gục",
    goldLabel: en ? "Unspent Gold" : "Vàng dư cuối trận",
    totalGoldLabel: en ? "Gold Earned" : "Tổng vàng kiếm được",
    victoryLabel: en ? "VICTORY" : "CHIẾN THẮNG",
    defeatLabel: en ? "DEFEAT" : "THẤT BẠI",
    dmgShort: en ? "Dmg" : "Sát thương",
    takenShort: en ? "Taken" : "Chịu đòn",
    visionShort: en ? "Vision" : "Tầm nhìn",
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
    goalsScorecardTitle: en ? "Macro Goals Summary" : "Tổng hợp mục tiêu Macro",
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
    questsTitle: en ? "MACRO HINTS" : "GỢI Ý MACRO",
    overlayMarkDone: en ? "Mark completed" : "Đánh dấu đã làm",
    overlayRejectQuest: en ? "Reject quest" : "Từ chối quest",
    overlayDoneReason: en ? "Completed in overlay" : "Đã hoàn thành trong overlay",
    overlayRejectReason: en ? "Rejected by player" : "Người chơi từ chối",
    overlayWatching: en ? "MC · MACRO COACH ACTIVE" : "MC · MACRO COACH ĐANG THEO DÕI",
    overlayReady: en ? "MACRO OVERLAY READY" : "MACRO OVERLAY SẴN SÀNG",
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
    settingsTitle: en ? "Macro Coach Settings" : "Cài đặt Macro Coach",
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
      ? "Macro Hints, Loading Prep & Voice"
      : "Gợi ý Macro, Loading Prep & Voice",
    champSelectModelLabel: en
      ? "Ban / Pick Draft Coach"
      : "Coach Cấm / Chọn (Ban/Pick)",
    insightModelLabel: en
      ? "Post-Match Deep AI Insight"
      : "Phân tích chuyên sâu sau trận",
    macroHintIntervalLabel: en
      ? "Macro Hint Interval (s)"
      : "Chu kỳ gợi ý Macro (s)",
    enableTts: en ? "Enable TTS (No Beeps)" : "Bật TTS (Không Bíp)",
    coachModeOn: en ? "Coach ON" : "Coach BẬT",
    trackerOnlyMode: en ? "Tracker Only" : "Chỉ Tracker",
    toggleCoachTooltip: en
      ? "Toggle AI coaching in-game (off = Tracker-Only: records live game, 10-player stats & SQLite history with zero LLM/TTS/overlay)"
      : "Bật / tắt AI Coach trong trận (tắt = Chỉ Tracker: vẫn ghi dữ liệu trận, đủ 10 người sau trận & lưu SQLite nhưng tắt LLM/TTS/overlay)",
    enableCoachInGame: en
      ? "In-Game AI Coach (off = Tracker-Only mode)"
      : "Bật AI Coach trong trận (tắt = Chế độ Chỉ Tracker)",
    trackerOnlyBanner: en
      ? "Tracker-Only Mode active: in-game AI coach, voice & overlay are paused. Live scoreboard/events, full 10-player LCU post-game stats, SQLite history & manual AI review remain active."
      : "Đang bật chế độ Chỉ Tracker: AI coach, giọng đọc & overlay trong trận đã tắt. Vẫn tự động ghi diễn biến trận, đủ 10 người sau trận, lưu SQLite & hỗ trợ AI Review / Copy Prompt.",
    enableOverlay: en ? "In-Game Overlay" : "Overlay trong game",
    enableOverlayPeek: en
      ? "Auto-peek overlay on new macro hint (off = TAB only)"
      : "Tự hiện overlay vài giây khi có gợi ý mới (tắt = chỉ xem khi giữ TAB)",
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
    ttsOn: en ? "TTS ON" : "TTS BẬT",
    ttsOff: en ? "TTS OFF" : "TẮT TTS",
    toggleTtsTooltip: en
      ? "Quickly mute or unmute coach voice (TTS)"
      : "Bật / tắt nhanh giọng đọc coach (TTS)",
    matchHistoryTitle: en ? "Match History (SQLite)" : "Lịch sử trận đấu (SQLite)",
    matchesCount: en ? "matches" : "trận",
    noSavedMatches: en
      ? "No matches saved yet. Completed matches and AI insights are stored automatically in SQLite."
      : "Chưa có trận nào được lưu. Kết thúc trận sẽ tự lưu đầy đủ thông số & AI Insight vào SQLite.",
    deleteMatchTooltip: en ? "Delete match" : "Xóa trận này",
    selectMatchHint: en
      ? "Select a match from History on the left or finish a game to view full 10-player stats and AI Review."
      : "Chọn 1 trận ở cột Lịch sử bên trái hoặc hoàn thành trận mới để xem thông số 10 người & AI Review.",
    gameDbTitle: en ? "LoL Game Knowledge DB (SQLite)" : "Cơ sở dữ liệu LoL (SQLite)",
    syncGameDbBtn: en ? "Sync Patch DB" : "Đồng bộ DB",
    syncingDb: en ? "Syncing..." : "Đang đồng bộ...",
    champsShort: en ? "champs" : "tướng",
    itemsShort: en ? "items" : "trang bị",
    cancel: en ? "Cancel" : "Hủy",
    save: en ? "Save Settings" : "Lưu cài đặt",
    riotDisclaimer:
      "Macro Coach isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.",
  };
}
