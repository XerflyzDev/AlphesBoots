import type { DiffOutcome, Lang } from "../types/ipc";

export interface Copy {
  nav: {
    dashboard: string;
    tweaks: string;
    advisor: string;
  };
  engine: {
    connected: string;
    disconnected: string;
    preview: string;
    pid: string;
    retry: string;
    retrying: string;
    disconnectedTitle: string;
    disconnectedBody: string;
    previewBanner: string;
  };
  footer: {
    ephemeralNotice: string;
    trayStatus: string;
    hotkeyLabel: string;
  };
  dashboard: {
    title: string;
    stateIdle: string;
    stateActive: string;
    stateApplying: string;
    stateReverting: string;
    heroTitleIdle: string;
    heroTitleActive: string;
    heroSubtitleIdle: string;
    heroSubtitleActive: (applied: number, total: number) => string;
    btnEnableBoost: string;
    btnDisableBoost: string;
    btnApplying: string;
    btnReverting: string;
    btnRestoreAll: string;
    btnRestoring: string;
    restoreAllHint: string;
    recoveryBannerTitle: string;
    hwCpu: string;
    hwX3dGuardOn: string;
    hwStandardTopology: string;
    hwPower: string;
    hwModernStandby: string;
    hwClassicS3: string;
    hwPowerUnknown: string;
    hwAcPower: string;
    hwBatteryPower: string;
    hwDesktopAc: string;
    hwPrivilege: string;
    hwAdmin: string;
    hwStandardUser: string;
    hwAdminNote: string;
    hwAntiCheat: string;
    hwAntiCheatValue: string;
    hwAntiCheatDetail: string;
    diffHeading: string;
    diffSubtitle: string;
    diffToggleShow: string;
    diffToggleHide: string;
    diffSummaryIdle: (count: number) => string;
    diffSummaryActive: (applied: number, skipped: number, failed: number) => string;
    filterAll: string;
    filterApplied: string;
    filterRestored: string;
    filterSkipped: string;
    colTweak: string;
    colBefore: string;
    colAfter: string;
    colStatus: string;
    emptyDiffTitle: string;
    emptyDiffBody: string;
    noFilteredDiff: string;
    activeGuardsSummary: (audioCount: number, hasFg: boolean) => string;
  };
  outcomes: Record<DiffOutcome, string>;
  tweaks: {
    title: string;
    subtitle: string;
    sectionPreset: string;
    sectionProcesses: string;
    saveBarDirty: string;
    saveBtn: string;
    savingBtn: string;
    discardBtn: string;
    savedToast: string;
    activeNotice: string;
    revertPrefix: string;
    adminBadge: string;
    x3dBadge: string;
    ecoQosTitle: string;
    ecoQosTag: string;
    ecoQosDesc: string;
    ecoQosRevert: string;
    powerTitle: string;
    powerTag: string;
    powerDesc: string;
    powerRevert: string;
    powerAcOnlyLabel: string;
    powerAcOnlyDesc: string;
    servicesTitle: string;
    servicesTag: string;
    servicesDesc: string;
    servicesRevert: string;
    servicesDefaultLabel: string;
    servicesSpoolerLabel: string;
    servicesSpoolerDesc: string;
    servicesDiagTrackLabel: string;
    servicesDiagTrackDesc: string;
    servicesStartTypeNote: string;
    wifiTitle: string;
    wifiTag: string;
    wifiDesc: string;
    wifiRevert: string;
    soundCueTitle: string;
    soundCueDesc: string;
    hotkeyTitle: string;
    hotkeyDesc: string;
    whitelistTitle: string;
    whitelistDesc: string;
    wasapiTitle: string;
    wasapiDesc: (audioCount: number) => string;
    whitelistPlaceholder: string;
    targetsTitle: string;
    targetsDesc: string;
    targetsDefaultHeading: string;
    targetsCustomHeading: string;
    targetsPlaceholder: string;
    addBtn: string;
    removeLabel: string;
    emptyCustomTargets: string;
    emptyWhitelist: string;
    invalidExeHint: string;
    duplicateHint: string;
  };
  advisor: {
    title: string;
    readOnlyBadge: string;
    subtitle: string;
    refreshBtn: string;
    refreshingBtn: string;
    lastChecked: string;
    currentLabel: string;
    recommendedLabel: string;
    rebootBadge: string;
    faceitWarningTitle: string;
    dndTitle: string;
    dndSubtitle: string;
    dndSteps: string[];
    dndSettingsPath: string;
    copyPathBtn: string;
    copiedPathBtn: string;
    loadingText: string;
    severityLabels: {
      good: string;
      info: string;
      advisory: string;
      warning: string;
      security_risk: string;
    };
  };
}

export const STRINGS: Record<Lang, Copy> = {
  th: {
    nav: {
      dashboard: "หน้าหลัก",
      tweaks: "ปรับแต่ง & ข้อยกเว้น",
      advisor: "ตรวจเช็คระบบ",
    },
    engine: {
      connected: "Tray Engine เชื่อมต่อแล้ว",
      disconnected: "Tray Engine ไม่ได้เชื่อมต่อ",
      preview: "โหมดตัวอย่างเบราว์เซอร์",
      pid: "PID",
      retry: "เชื่อมต่อใหม่",
      retrying: "กำลังเชื่อมต่อ...",
      disconnectedTitle: "ไม่สามารถเชื่อมต่อ alphes-tray.exe ได้",
      disconnectedBody:
        "ระบบพยายามเปิด alphes-tray.exe อัตโนมัติแล้วแต่ยังเชื่อม Named Pipe ไม่สำเร็จ ตรวจสอบว่าไฟล์ alphes-tray.exe อยู่ในโฟลเดอร์เดียวกันแล้วกดลองใหม่",
      previewBanner:
        "กำลังแสดงข้อมูลจำลองในเบราว์เซอร์ (เปิดผ่าน alphes-ui.exe เพื่อสั่งงาน Named Pipe จริง)",
    },
    footer: {
      ephemeralNotice:
        "ปิดหน้าต่างนี้ = ออกจาก UI ทันที (0 MB RAM · 0 MB VRAM ระหว่างเล่นเกม)",
      trayStatus: "alphes-tray ทำงานเงียบใน Tray (~1.8 MB RAM)",
      hotkeyLabel: "คีย์ลัด",
    },
    dashboard: {
      title: "Boost Control",
      stateIdle: "IDLE",
      stateActive: "BOOST ACTIVE",
      stateApplying: "กำลังเปิดใช้งาน",
      stateReverting: "กำลังคืนค่าเดิม",
      heroTitleIdle: "พร้อมเริ่มโหมด Boost",
      heroTitleActive: "กำลังเปิดใช้งาน Boost Mode",
      heroSubtitleIdle:
        "ลดภาระแอปเบื้องหลังและปรับพลังงานตามฮาร์ดแวร์อย่างปลอดภัย โดยไม่แตะ Process เกมและไม่ลงไดรเวอร์",
      heroSubtitleActive: (applied, total) =>
        `ใช้งานจริง ${applied} จาก ${total} รายการ — ทุกค่าถูกบันทึก Snapshot ไว้เพื่อคืนค่าเดิมครบถ้วน`,
      btnEnableBoost: "เปิด Boost",
      btnDisableBoost: "ปิด Boost & คืนค่า",
      btnApplying: "กำลังปรับค่า...",
      btnReverting: "กำลังคืนค่า...",
      btnRestoreAll: "Restore All",
      btnRestoring: "กำลังกู้คืน...",
      restoreAllHint: "บังคับคืนค่าทุกอย่างจาก Journal ทันที (Panic Reset)",
      recoveryBannerTitle: "ระบบกู้คืนค่าจาก Journal อัตโนมัติเมื่อเริ่มต้น",
      hwCpu: "CPU & X3D Guard",
      hwX3dGuardOn: "Dual-CCD X3D Guard ON",
      hwStandardTopology: "Standard Topology",
      hwPower: "Power Topology",
      hwModernStandby: "Modern Standby (S0ix)",
      hwClassicS3: "Classic S3 Desktop",
      hwPowerUnknown: "ตรวจไม่พบ",
      hwAcPower: "เสียบปลั๊ก AC",
      hwBatteryPower: "ใช้แบตเตอรี่ DC",
      hwDesktopAc: "Desktop AC",
      hwPrivilege: "สิทธิ์การทำงาน",
      hwAdmin: "Administrator",
      hwStandardUser: "Standard User",
      hwAdminNote: "Service Pause ต้องใช้สิทธิ์ Admin",
      hwAntiCheat: "Anti-Cheat Safety",
      hwAntiCheatValue: "0 Game Handles · 0 Drivers",
      hwAntiCheatDetail: "ไม่ Inject ไม่ยุ่ง Process เกม",
      diffHeading: "รายการเปลี่ยนแปลงจริง (Before → After → Verified Restored)",
      diffSubtitle:
        "แสดงค่าก่อน-หลังจริงทุกโมดูลพร้อมป้ายคอขวดตามความจริง ไม่มีตัวเลข FPS หลอก",
      diffToggleShow: "ดูรายละเอียด",
      diffToggleHide: "ซ่อนรายละเอียด",
      diffSummaryIdle: (count) =>
        count > 0
          ? `บันทึกล่าสุด ${count} โมดูล · ยืนยันสถานะคืนค่าครบถ้วน`
          : "4 โมดูล Safe Preset พร้อมทำงาน · กดเพื่อดูรายละเอียด Before → After",
      diffSummaryActive: (applied, skipped, failed) =>
        `ใช้งานอยู่ ${applied} รายการ${skipped > 0 ? ` · ข้าม/เตือน ${skipped}` : ""} · ${failed} ข้อผิดพลาด`,
      filterAll: "ทั้งหมด",
      filterApplied: "ใช้งานอยู่",
      filterRestored: "คืนค่าแล้ว",
      filterSkipped: "ข้าม / เตือน",
      colTweak: "โมดูล & คอขวดที่ช่วย",
      colBefore: "ค่าก่อนหน้า (Before)",
      colAfter: "ค่าปัจจุบัน / หลังปรับ (After)",
      colStatus: "สถานะการตรวจสอบ",
      emptyDiffTitle: "ยังไม่มีรายการเปลี่ยนแปลงในรอบนี้",
      emptyDiffBody:
        "เมื่อกดเปิด Boost หรือใช้คีย์ลัด Ctrl+Alt+B ระบบจะบันทึกค่าเดิมลง Write-Ahead Journal และแสดงรายการเปลี่ยนแปลงทุกบรรทัดที่นี่",
      noFilteredDiff: "ไม่มีรายการที่ตรงกับตัวกรองนี้",
      activeGuardsSummary: (audioCount, hasFg) =>
        `กำลังป้องกันอัตโนมัติ: แอปเสียง WASAPI ${audioCount} รายการ${
          hasFg ? " · หน้าต่างที่ใช้งานอยู่" : ""
        } · OS/Anti-Cheat Denylist`,
    },
    outcomes: {
      applied: "ใช้งานแล้ว",
      verified_restored: "ยืนยันคืนค่าแล้ว",
      skipped: "ข้ามไว้",
      bypassed_safety: "ข้ามโดย Safety Guard",
      requires_admin: "ต้องใช้สิทธิ์ Admin",
      not_applicable: "ไม่เกี่ยวข้องกับเครื่องนี้",
      warning: "เสร็จสิ้น (มีข้อสังเกต)",
      failed: "ไม่สำเร็จ",
    },
    tweaks: {
      title: "ปรับแต่ง & รายชื่อข้อยกเว้น",
      subtitle:
        "เลือกเปิด/ปิดเฉพาะ 4 โมดูล Safe Preset ที่คืนค่าได้ 100% โดยไม่ต้องรีสตาร์ทเครื่อง",
      sectionPreset: "Safe Preset Tweaks (คืนค่าได้ทันทีเมื่อปิด Boost)",
      sectionProcesses: "การป้องกัน Process & เป้าหมายเบื้องหลัง",
      saveBarDirty: "มีการแก้ไขที่ยังไม่ได้บันทึก",
      saveBtn: "บันทึกการตั้งค่า",
      savingBtn: "กำลังบันทึก...",
      discardBtn: "ยกเลิกการแก้",
      savedToast: "บันทึกการตั้งค่าแล้ว",
      activeNotice:
        "Boost กำลังทำงานอยู่ — การเปลี่ยนตัวเลือกจะถูกบันทึกและมีผลเมื่อกดปิด/เปิด Boost รอบถัดไป",
      revertPrefix: "การคืนค่า:",
      adminBadge: "ต้องใช้ Admin",
      x3dBadge: "ข้ามอัตโนมัติบน Dual-CCD X3D",
      ecoQosTitle: "Background App Containment (EcoQoS + Idle)",
      ecoQosTag: "CPU / 1% Lows",
      ecoQosDesc:
        "ลดระดับความสำคัญเฉพาะแอปเบื้องหลังที่ไม่ใช่เกม (เบราว์เซอร์, launcher helper, updater) ให้ไปใช้ EcoQoS + IDLE_PRIORITY_CLASS เพื่อลดอาการกระตุก 1% Low และดันงานเบื้องหลังไป E-Cores โดยไม่เคยเปิด Handle แตะเกม",
      ecoQosRevert:
        "ล้างค่า PowerThrottling กลับให้ OS จัดการและคืน Priority Class เดิมจาก Snapshot",
      powerTitle: "Hardware-Aware Power Boost",
      powerTag: "Laptop AC / Clocks",
      powerDesc:
        "ปรับโหมดพลังงานให้เหมาะกับสถาปัตยกรรมเครื่อง: ใช้ Best Performance Overlay บน Modern Standby (S0ix) หรือโคลนแผนพลังงานชั่วคราวบน Classic S3 (ไม่แก้แผนหลักของผู้ใช้) และข้ามอัตโนมัติบน Dual-CCD AMD X3D เพื่อรักษา Core Parking",
      powerRevert:
        "คืน Power Overlay เดิมแยกตามสถานะ AC/DC หรือลบแผนโคลนชั่วคราวแล้วสลับกลับแผนเดิม",
      powerAcOnlyLabel: "เปิด Power Boost เฉพาะเมื่อเสียบปลั๊ก AC (แนะนำสำหรับโน้ตบุ๊ก)",
      powerAcOnlyDesc: "ป้องกันแบตหมดไวและคืนค่า DC Overlay แยกอย่างถูกต้องเมื่อถอดปลั๊ก",
      servicesTitle: "Safe Background Service Pause",
      servicesTag: "Background I/O & CPU",
      servicesDesc:
        "หยุดชั่วคราวเฉพาะ Service ที่อยู่ใน Allowlist ปลอดภัยและไม่มี Dependent ทำงานอยู่ เพื่อลด Disk/CPU แทรกระหว่างเล่นเกม",
      servicesRevert:
        "สั่ง Start กลับเฉพาะ Service ที่ระบบเป็นคนหยุดไว้ในรอบนั้น (ไม่ยุ่ง StartType)",
      servicesDefaultLabel: "ค่าพื้นฐาน: WSearch (Search Indexer) และ BITS (Background Transfer)",
      servicesSpoolerLabel: "Spooler (Print Spooler)",
      servicesSpoolerDesc: "หยุดเฉพาะเมื่อตรวจแล้วว่าไม่มีงานพิมพ์ค้างอยู่ในคิว",
      servicesDiagTrackLabel: "DiagTrack (Connected User Experiences & Telemetry)",
      servicesDiagTrackDesc: "หยุด Telemetry เบื้องหลังชั่วคราวระหว่างเล่นเกม",
      servicesStartTypeNote: "Golden Rule: ไม่เคยเปลี่ยน StartType เป็น Disabled — รีสตาร์ทแล้วปกติเสมอ",
      wifiTitle: "Wi-Fi Latency Mode (Media Streaming)",
      wifiTag: "Ping Jitter (Not FPS)",
      wifiDesc:
        "เปิดโหมด wlan_intf_opcode_media_streaming_mode เพื่อลดอาการ Ping พุ่ง 50–200ms จากการสแกนหาสัญญาณ Wi-Fi เบื้องหลัง (ข้ามอัตโนมัติหากใช้สาย LAN)",
      wifiRevert: "ปิด Media Streaming Mode กลับสู่ค่าก่อนหน้าของแต่ละ Wi-Fi Adapter",
      soundCueTitle: "เสียงแจ้งเตือนเบาๆ เมื่อสลับ Boost",
      soundCueDesc: "ส่งเสียง Win32 Beep สั้นๆ เพื่อยืนยันสถานะเมื่อกดคีย์ลัดจากในเกม",
      hotkeyTitle: "คีย์ลัดสำหรับสลับ Boost",
      hotkeyDesc: "ลงทะเบียนด้วย Win32 RegisterHotKey (ไม่ใช้ Keyboard Hook ที่เสี่ยง Anti-Cheat)",
      whitelistTitle: "Process Whitelist (ห้ามแตะต้อง)",
      whitelistDesc:
        "แอปในรายการนี้จะไม่ถูกปรับ EcoQoS หรือ Idle Priority เด็ดขาด",
      wasapiTitle: "WASAPI Active Audio Protection (เปิดอัตโนมัติตลอดเวลา)",
      wasapiDesc: (count) =>
        count > 0
          ? `ตรวจพบแอปกำลังเล่นเสียงอยู่ ${count} Process — ป้องกัน Discord/Spotify/OBS กระตุกโดยอัตโนมัติ`
          : "ตรวจจับแอปที่มีเสียงออกอยู่ (Discord, Spotify, OBS) และหน้าต่าง Foreground อัตโนมัติไม่ให้ถูกลด Priority",
      whitelistPlaceholder: "เช่น obs64.exe หรือ teamspeak.exe",
      targetsTitle: "เป้าหมายลดภาระเบื้องหลัง (EcoQoS Targets)",
      targetsDesc:
        "เฉพาะ Process ที่ตรงกับรายชื่อนี้เท่านั้นที่จะถูกลดระดับ (ระบบไม่แตะเกม, Session 0, PPL, และ Anti-Cheat)",
      targetsDefaultHeading: "ค่าเริ่มต้นของระบบ (Built-in Background Hogs)",
      targetsCustomHeading: "เป้าหมายเพิ่มเติมของคุณ",
      targetsPlaceholder: "เช่น notion.exe หรือ slack.exe",
      addBtn: "เพิ่ม",
      removeLabel: "ลบ",
      emptyCustomTargets: "ยังไม่มีเป้าหมายเพิ่มเติม — ระบบใช้รายการเบื้องหลังมาตรฐานด้านบน",
      emptyWhitelist: "ยังไม่มีรายการเพิ่มเติม (ระบบยังคงป้องกัน WASAPI, Foreground และ Anti-Cheat อัตโนมัติ)",
      invalidExeHint: "กรุณาระบุชื่อไฟล์ลงท้ายด้วย .exe เช่น discord.exe (ไม่มีช่องว่างหรือ path)",
      duplicateHint: "มีชื่อนี้อยู่ในรายการแล้ว",
    },
    advisor: {
      title: "Setup Advisor — ตรวจเช็คการตั้งค่าระบบ",
      readOnlyBadge: "Read-Only · ไม่แก้ค่าระบบอัตโนมัติ",
      subtitle:
        "ตรวจสอบค่าสำคัญระดับฮาร์ดแวร์และ Windows ที่มีผลต่อความลื่นจริง (ค่าที่ต้องรีสตาร์ทหรือมีผลด้านความปลอดภัยจะไม่ถูกใส่ในปุ่ม Boost)",
      refreshBtn: "ตรวจเช็คใหม่",
      refreshingBtn: "กำลังตรวจสอบ...",
      lastChecked: "ตรวจล่าสุด",
      currentLabel: "ค่าปัจจุบัน",
      recommendedLabel: "คำแนะนำ",
      rebootBadge: "ต้องรีสตาร์ทหากปรับ",
      faceitWarningTitle: "คำเตือน FACEIT Anti-Cheat & ความปลอดภัยระบบ",
      dndTitle: "ตั้งค่า Native Win11 Gaming Do Not Disturb (DND)",
      dndSubtitle:
        "Windows 11 ไม่มี Public API สำหรับสลับ Focus Assist — AlphesBoots จึงไม่ใช้แฮ็ก Registry/WNF ที่พังง่าย แนะนำให้เปิดฟีเจอร์แท้ของ Windows 11 แทน:",
      dndSteps: [
        "เปิด Windows Settings → System → Notifications",
        "คลิกขยายหัวข้อ Turn on do not disturb automatically",
        "ติ๊กเลือก When playing a game (และ When using an app in full-screen mode หากต้องการ)",
      ],
      dndSettingsPath: "ms-settings:notifications",
      copyPathBtn: "คัดลอกลิงก์ Settings",
      copiedPathBtn: "คัดลอกแล้ว",
      loadingText: "กำลังอ่านข้อมูลฮาร์ดแวร์และสถานะ Windows...",
      severityLabels: {
        good: "เหมาะสมแล้ว",
        info: "ข้อมูลอ้างอิง",
        advisory: "ควรตรวจสอบ",
        warning: "พบจุดที่ควรแก้",
        security_risk: "ข้อควรระวัง AC / ความปลอดภัย",
      },
    },
  },
  en: {
    nav: {
      dashboard: "Dashboard",
      tweaks: "Tweaks & Whitelist",
      advisor: "Setup Advisor",
    },
    engine: {
      connected: "Tray Engine Connected",
      disconnected: "Tray Engine Disconnected",
      preview: "Browser Preview Mode",
      pid: "PID",
      retry: "Retry",
      retrying: "Connecting...",
      disconnectedTitle: "Unable to connect to alphes-tray.exe",
      disconnectedBody:
        "Auto-launching alphes-tray.exe did not respond on the Named Pipe. Verify alphes-tray.exe is in the same folder and click Retry.",
      previewBanner:
        "Showing simulated preview data in browser (launch via alphes-ui.exe to connect to the live Named Pipe).",
    },
    footer: {
      ephemeralNotice:
        "Closing exits UI completely (0 MB RAM · 0 MB VRAM in-game)",
      trayStatus: "alphes-tray stays in system tray (~1.8 MB RAM)",
      hotkeyLabel: "Hotkey",
    },
    dashboard: {
      title: "Boost Control",
      stateIdle: "IDLE",
      stateActive: "BOOST ACTIVE",
      stateApplying: "APPLYING",
      stateReverting: "REVERTING",
      heroTitleIdle: "Ready to engage Boost",
      heroTitleActive: "Boost Mode Active",
      heroSubtitleIdle:
        "Contains background noise and optimizes power topology safely — zero game handles, zero kernel drivers.",
      heroSubtitleActive: (applied, total) =>
        `${applied} of ${total} safe modules active — original state snapshotted in write-ahead journal.`,
      btnEnableBoost: "Enable Boost",
      btnDisableBoost: "Disable Boost",
      btnApplying: "Applying...",
      btnReverting: "Reverting...",
      btnRestoreAll: "Restore All",
      btnRestoring: "Restoring...",
      restoreAllHint: "Panic reset: force full journal rollback and verify clean state",
      recoveryBannerTitle: "Startup journal recovery executed automatically",
      hwCpu: "CPU & X3D Guard",
      hwX3dGuardOn: "Dual-CCD X3D Guard ON",
      hwStandardTopology: "Standard Topology",
      hwPower: "Power Topology",
      hwModernStandby: "Modern Standby (S0ix)",
      hwClassicS3: "Classic S3 Desktop",
      hwPowerUnknown: "Unknown",
      hwAcPower: "AC Plugged In",
      hwBatteryPower: "Battery (DC)",
      hwDesktopAc: "Desktop AC",
      hwPrivilege: "Privilege Level",
      hwAdmin: "Administrator",
      hwStandardUser: "Standard User",
      hwAdminNote: "Service Pause requires Admin",
      hwAntiCheat: "Anti-Cheat Safety",
      hwAntiCheatValue: "0 Game Handles · 0 Drivers",
      hwAntiCheatDetail: "Invert-the-Problem containment",
      diffHeading: "Exact Changes Log (Before → After → Verified Restored)",
      diffSubtitle:
        "Transparent snapshot diff for every module with honest bottleneck tags — never fabricated FPS percentages.",
      diffToggleShow: "Inspect Diff",
      diffToggleHide: "Hide Diff",
      diffSummaryIdle: (count) =>
        count > 0
          ? `${count} module entries logged · Verified clean`
          : "4 Safe Preset modules armed · Expand to audit Before → After",
      diffSummaryActive: (applied, skipped, failed) =>
        `${applied} active${skipped > 0 ? ` · ${skipped} skipped/guarded` : ""} · ${failed} errors`,
      filterAll: "All",
      filterApplied: "Applied",
      filterRestored: "Restored",
      filterSkipped: "Skipped / Warn",
      colTweak: "Tweak & Bottleneck",
      colBefore: "Before",
      colAfter: "After / Current",
      colStatus: "Verification",
      emptyDiffTitle: "No session changes recorded yet",
      emptyDiffBody:
        "Toggle Boost ON or press Ctrl+Alt+B to snapshot current settings to the write-ahead journal and audit every change here.",
      noFilteredDiff: "No entries match this filter.",
      activeGuardsSummary: (audioCount, hasFg) =>
        `Active auto-guards: ${audioCount} WASAPI audio proc(s)${
          hasFg ? " · Foreground window" : ""
        } · Hardcoded OS/AC Denylist`,
    },
    outcomes: {
      applied: "Applied",
      verified_restored: "Verified Restored",
      skipped: "Skipped",
      bypassed_safety: "Bypassed (Guard)",
      requires_admin: "Requires Admin",
      not_applicable: "Not Applicable",
      warning: "Warning",
      failed: "Failed",
    },
    tweaks: {
      title: "Tweaks & Whitelist",
      subtitle:
        "Configure the 4 vetted Safe Preset modules — all cleanly reversible with zero reboot required.",
      sectionPreset: "Safe Preset Modules (Instant ON / OFF)",
      sectionProcesses: "Process Protection & Background Targets",
      saveBarDirty: "You have unsaved configuration changes",
      saveBtn: "Save Changes",
      savingBtn: "Saving...",
      discardBtn: "Discard",
      savedToast: "Configuration saved",
      activeNotice:
        "Boost is currently active — config updates save immediately and apply on the next Boost cycle.",
      revertPrefix: "Revert:",
      adminBadge: "Admin",
      x3dBadge: "Auto-skipped on Dual-CCD X3D",
      ecoQosTitle: "Background App Containment (EcoQoS + Idle)",
      ecoQosTag: "CPU / 1% Lows",
      ecoQosDesc:
        "Applies EcoQoS and IDLE_PRIORITY_CLASS exclusively to matched non-game background apps (browsers, updaters, helpers) to curb 1% low preemption spikes and steer background threads to E-cores without ever touching games.",
      ecoQosRevert:
        "Clears PowerThrottling back to OS-managed scheduling and restores original Priority Class.",
      powerTitle: "Hardware-Aware Power Boost",
      powerTag: "Laptop AC / Clocks",
      powerDesc:
        "Adapts to detected hardware: uses Best Performance Overlay on Modern Standby (S0ix) or a temporary cloned plan on Classic S3 (user's original plan untouched). Automatically skipped on Dual-CCD AMD X3D to preserve Core Parking.",
      powerRevert:
        "Restores snapshotted AC/DC Power Overlay or deletes the temporary cloned plan and reverts active GUID.",
      powerAcOnlyLabel: "AC Power Only (recommended for laptops)",
      powerAcOnlyDesc: "Skips boost on battery and tracks AC/DC transitions cleanly on revert.",
      servicesTitle: "Safe Background Service Pause",
      servicesTag: "Background I/O & CPU",
      servicesDesc:
        "Temporarily stops strictly allowlisted background services with zero active dependents to reduce mid-match disk and CPU spikes.",
      servicesRevert:
        "Restarts only services stopped by AlphesBoots during this session (StartType is never modified).",
      servicesDefaultLabel: "Default allowlist: WSearch (Windows Search) & BITS (Background Transfers)",
      servicesSpoolerLabel: "Spooler (Print Spooler)",
      servicesSpoolerDesc: "Paused only when verified print queue is empty.",
      servicesDiagTrackLabel: "DiagTrack (Telemetry)",
      servicesDiagTrackDesc: "Temporarily paused while Boost is active.",
      servicesStartTypeNote: "Golden Rule: Service StartType is never changed to Disabled.",
      wifiTitle: "Wi-Fi Latency Mode (Media Streaming)",
      wifiTag: "Ping Jitter (Not FPS)",
      wifiDesc:
        "Enables wlan_intf_opcode_media_streaming_mode to prevent 50–200ms periodic background Wi-Fi scan ping spikes (skipped cleanly on Ethernet).",
      wifiRevert: "Restores previous Media Streaming Mode state on each modified WLAN interface.",
      soundCueTitle: "Subtle toggle sound cue",
      soundCueDesc: "Plays a brief Win32 beep when toggling Boost via global hotkey.",
      hotkeyTitle: "Global toggle hotkey",
      hotkeyDesc: "Registered via Win32 RegisterHotKey (never WH_KEYBOARD_LL hooks).",
      whitelistTitle: "Protected Whitelist",
      whitelistDesc:
        "Executables listed here are never throttled or lowered in priority.",
      wasapiTitle: "WASAPI Active Audio Protection (Always On)",
      wasapiDesc: (count) =>
        count > 0
          ? `${count} active audio render process(es) currently protected alongside foreground window & OS/AC denylist.`
          : "Automatically protects active audio streams (Discord, Spotify, OBS), focused window, and OS/anti-cheat processes.",
      whitelistPlaceholder: "e.g. obs64.exe or teamspeak.exe",
      targetsTitle: "Background Containment Targets",
      targetsDesc:
        "Only matched background hogs are demoted — games, Session 0, PPL, and anti-cheat processes are strictly excluded.",
      targetsDefaultHeading: "Built-in Background Targets",
      targetsCustomHeading: "Custom Extra Targets",
      targetsPlaceholder: "e.g. notion.exe or slack.exe",
      addBtn: "Add",
      removeLabel: "Remove",
      emptyCustomTargets: "No custom targets added — using built-in background targets above.",
      emptyWhitelist: "No custom entries (WASAPI audio, foreground, and OS/AC denylist stay active).",
      invalidExeHint: "Enter an executable name ending in .exe (e.g. discord.exe, no spaces or paths).",
      duplicateHint: "Already in this list.",
    },
    advisor: {
      title: "Setup Advisor",
      readOnlyBadge: "Read-Only · Zero Automatic Edits",
      subtitle:
        "Hardware and Windows configuration audit for genuine performance bottlenecks, display settings, and anti-cheat compatibility.",
      refreshBtn: "Refresh Audit",
      refreshingBtn: "Auditing...",
      lastChecked: "Last checked",
      currentLabel: "Current",
      recommendedLabel: "Guidance",
      rebootBadge: "Reboot required if changed",
      faceitWarningTitle: "FACEIT Anti-Cheat & Security Warning",
      dndTitle: "Native Windows 11 Gaming Do Not Disturb (DND)",
      dndSubtitle:
        "Windows 11 exposes no public Focus Assist toggle API. Instead of fragile undocumented WNF hacks, enable Windows 11's built-in automatic Gaming DND once:",
      dndSteps: [
        "Open Windows Settings → System → Notifications",
        "Expand Turn on do not disturb automatically",
        "Check When playing a game (and optionally When using an app in full-screen mode)",
      ],
      dndSettingsPath: "ms-settings:notifications",
      copyPathBtn: "Copy Settings URI",
      copiedPathBtn: "Copied",
      loadingText: "Inspecting hardware and Windows settings...",
      severityLabels: {
        good: "Optimal",
        info: "Info",
        advisory: "Advisory",
        warning: "Action Recommended",
        security_risk: "AC / Security Caution",
      },
    },
  },
};
