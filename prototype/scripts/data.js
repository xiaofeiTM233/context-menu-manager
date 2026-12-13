// scripts/data.js
// 原型示例数据：场景、菜单项与增强规则。注册表路径仅用于界面展示，不读写真实注册表。

window.CMM_DATA = (() => {
  const scopes = [
    {
      id: 'file',
      name: '文件',
      icon: 'i-file',
      desc: '管理右键点击任意文件时出现的菜单项',
      root: 'HKCU\\Software\\Classes\\*\\shell',
      hint: '文件场景的菜单项通常由第三方程序在安装时写入，禁用后该项会从所有文件类型的右键菜单中隐藏。',
    },
    {
      id: 'folder',
      name: '文件夹',
      icon: 'i-folder',
      desc: '管理右键点击文件夹时出现的菜单项',
      root: 'HKCU\\Software\\Classes\\Directory\\shell',
      hint: '文件夹场景与目录背景场景互不影响，前者作用于文件夹图标本身，后者作用于文件夹内的空白处。',
    },
    {
      id: 'background',
      name: '目录背景',
      icon: 'i-folder-open',
      desc: '管理在文件夹空白处右键时出现的菜单项',
      root: 'HKCU\\Software\\Classes\\Directory\\Background\\shell',
      hint: '此场景是第三方软件最常写入的位置，卸载残留通常也留在这里。',
    },
    {
      id: 'desktop',
      name: '桌面背景',
      icon: 'i-desktop',
      desc: '管理在桌面空白处右键时出现的菜单项',
      root: 'HKCU\\Software\\Classes\\DesktopBackground\\Shell',
      hint: '桌面场景默认只包含系统项，安装程序把菜单写到「目录背景」的情况更常见。',
    },
    {
      id: 'drive',
      name: '驱动器',
      icon: 'i-drive',
      desc: '管理右键点击磁盘分区时出现的菜单项',
      root: 'HKCU\\Software\\Classes\\Drive\\shell',
      hint: '格式化、BitLocker 等系统项受保护，只能查看位置，不能禁用。',
    },
    {
      id: 'new',
      name: '新建',
      icon: 'i-add',
      desc: '管理「新建」子菜单中可创建的文件类型',
      root: 'HKCU\\Software\\Classes',
      hint: '每个条目对应一个扩展名的 ShellNew 键，禁用时同时处理当前用户与所有用户两处。',
    },
    {
      id: 'sendto',
      name: '发送到',
      icon: 'i-send',
      desc: '管理「发送到」子菜单中的目标',
      root: '%APPDATA%\\Microsoft\\Windows\\SendTo',
      hint: '此场景实际是快捷方式目录，禁用会把 .lnk 移入备份目录，还原时再放回。',
    },
    {
      id: 'openwith',
      name: '打开方式',
      icon: 'i-openwith',
      desc: '管理「打开方式」列表中登记的程序',
      root: 'HKCU\\Software\\Classes\\Applications',
      hint: '删除登记项不会卸载程序，只会让它不再出现在打开方式列表里。',
    },
    {
      id: 'winx',
      name: 'WinX 菜单',
      icon: 'i-grid',
      desc: '管理 Win + X 与开始按钮右键菜单',
      root: '%LOCALAPPDATA%\\Microsoft\\Windows\\WinX',
      hint: 'WinX 菜单由若干分组目录中的快捷方式拼成，改动后需要重启资源管理器。',
    },
    {
      id: 'win11',
      name: 'Win11 新菜单',
      icon: 'i-package',
      desc: '管理 Windows 11 一级菜单中的 Packaged COM 扩展',
      root: 'HKCU\\Software\\Classes\\PackagedCom\\Package',
      hint: '新式菜单项由打包应用通过稀疏包注册，禁用即删除包下的 Class 声明，重启资源管理器后生效。',
    },
    {
      id: 'custom',
      name: '自定义项',
      icon: 'i-sparkle',
      desc: '你自己添加的菜单项，可完全自定义命令与图标',
      root: 'HKCU\\Software\\Classes',
      hint: '自定义项按扩展名生效，命令支持 %1 与 %V 占位符。',
    },
  ];

  const rootOf = (id) => scopes.find((s) => s.id === id).root;
  const levels = { user: '当前用户', machine: '所有用户' };
  let seq = 0;

  function it(scopeId, name, o = {}) {
    seq += 1;
    return {
      id: `${scopeId}-${seq}`,
      scope: scopeId,
      name,
      kind: o.kind || 'thirdparty',
      enabled: o.enabled !== false,
      locked: Boolean(o.locked),
      command: o.command || '',
      registry: o.registry || (o.key ? `${o.root || rootOf(scopeId)}\\${o.key}` : rootOf(scopeId)),
      brand: o.brand || '未知程序',
      clsid: o.clsid || '',
      pack: o.pack || '',
      level: o.level || (o.kind === 'system' ? 'machine' : 'user'),
      note: o.note || '',
    };
  }

  const winxPath = (file) => `%LOCALAPPDATA%\\Microsoft\\Windows\\WinX\\Group3\\${file}`;

  const items = {
    file: [
      it('file', '打开', { kind: 'system', locked: true, key: 'open', brand: 'Windows', command: 'explorer.exe "%1"' }),
      it('file', '编辑', { kind: 'system', locked: true, key: 'edit', brand: 'Windows', command: '"C:\\Windows\\System32\\notepad.exe" "%1"' }),
      it('file', '打印', { kind: 'system', locked: true, key: 'print', brand: 'Windows', command: 'rundll32.exe shell32.dll,ShellExec_RunDLL /p "%1"' }),
      it('file', '压缩为 ZIP 文件', {
        brand: 'WinRAR',
        key: 'WinRAR',
        command: '"C:\\Program Files\\WinRAR\\WinRAR.exe" a -afzip "%1"',
      }),
      it('file', '解压到当前文件夹', {
        brand: 'WinRAR',
        key: 'WinRAR.ZIP',
        enabled: false,
        command: '"C:\\Program Files\\WinRAR\\WinRAR.exe" x "%1"',
      }),
      it('file', '使用 VS Code 打开', {
        brand: 'VS Code',
        key: 'VSCode',
        command: '"C:\\Users\\Public\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe" "%1"',
      }),
      it('file', '使用 PotPlayer 播放', {
        brand: 'PotPlayer',
        key: 'PotPlayerMini64',
        enabled: false,
        command: '"C:\\Program Files\\DAUM\\PotPlayer\\PotPlayerMini64.exe" "%1"',
      }),
      it('file', '上传至百度网盘', {
        brand: '百度网盘',
        key: 'BaiduNetdisk',
        enabled: false,
        command: '"C:\\Program Files\\BaiduNetdisk\\BaiduNetdisk.exe" -upload "%1"',
      }),
      it('file', '通过微信发送', {
        brand: '微信',
        key: 'WeChatSend',
        command: '"C:\\Program Files\\Tencent\\WeChat\\WeChat.exe" -sendfile "%1"',
      }),
      it('file', '通过 QQ 发送', {
        brand: 'QQ',
        key: 'QQSendFile',
        enabled: false,
        command: '"C:\\Program Files\\Tencent\\QQNT\\QQ.exe" -sendfile "%1"',
      }),
      it('file', '发送到', { kind: 'system', locked: true, key: 'sendto', brand: 'Windows' }),
      it('file', '固定到「开始」屏幕', { kind: 'system', locked: true, key: 'pintostartscreen', brand: 'Windows' }),
      it('file', '始终使用此应用打开', { kind: 'system', key: 'OpenWith', brand: 'Windows' }),
      it('file', '还原以前的版本', {
        kind: 'system',
        locked: true,
        key: '{9DB7A13C-F208-4981-8731-0BB71A89A665}',
        brand: 'Windows',
        clsid: '{9DB7A13C-F208-4981-8731-0BB71A89A665}',
      }),
      it('file', '使用 Microsoft Defender 扫描', { kind: 'system', locked: true, key: 'WindowsDefender', brand: 'Windows' }),
      it('file', '属性', { kind: 'system', locked: true, key: 'properties', brand: 'Windows' }),
    ],

    folder: [
      it('folder', '打开', { kind: 'system', locked: true, key: 'open', brand: 'Windows' }),
      it('folder', '在此处打开 PowerShell 窗口', { kind: 'system', key: 'PowerShell', brand: 'Windows', command: 'powershell.exe -NoExit -Command Set-Location -LiteralPath "%V"' }),
      it('folder', '在终端中打开', { kind: 'system', key: 'Windows.Terminal.OpenInTerminal', brand: 'Windows 终端', command: 'wt.exe -d "%V"' }),
      it('folder', '使用 VS Code 打开文件夹', { brand: 'VS Code', key: 'VSCode', command: '"...\\Code.exe" "%V"' }),
      it('folder', 'Git Bash Here', { brand: 'Git', key: 'git_shell', enabled: false, command: '"C:\\Program Files\\Git\\git-bash.exe" --cd="%V"' }),
      it('folder', 'TortoiseSVN → 版本库浏览器', { brand: 'TortoiseSVN', key: 'TortoiseSVN', enabled: false }),
      it('folder', '添加到 WinRAR 压缩文件', { brand: 'WinRAR', key: 'WinRAR', command: '"C:\\Program Files\\WinRAR\\WinRAR.exe" a "%1.rar" "%1"' }),
      it('folder', '共享', { kind: 'system', locked: true, key: 'Sharing', brand: 'Windows' }),
      it('folder', '还原以前的版本', { kind: 'system', locked: true, key: '{9DB7A13C-F208-4981-8731-0BB71A89A665}', brand: 'Windows', clsid: '{9DB7A13C-F208-4981-8731-0BB71A89A665}' }),
      it('folder', '固定到快速访问', { kind: 'system', key: 'pintohome', brand: 'Windows', enabled: false }),
      it('folder', '属性', { kind: 'system', locked: true, key: 'properties', brand: 'Windows' }),
    ],

    background: [
      it('background', '查看', { kind: 'system', locked: true, registry: 'HKCU\\Software\\Classes\\Directory\\Background\\shell\\view', brand: 'Windows' }),
      it('background', '排序方式', { kind: 'system', locked: true, key: 'sortby', brand: 'Windows' }),
      it('background', '刷新', { kind: 'system', locked: true, key: 'refresh', brand: 'Windows' }),
      it('background', '粘贴', { kind: 'system', locked: true, key: 'paste', brand: 'Windows' }),
      it('background', '粘贴快捷方式', { kind: 'system', locked: true, key: 'Pasteshcut', enabled: false, brand: 'Windows' }),
      it('background', '在终端中打开', { kind: 'system', key: 'Windows.Terminal.OpenInTerminal', brand: 'Windows 终端', command: 'wt.exe -d "%V"' }),
      it('background', '新建', { kind: 'system', locked: true, key: 'new', brand: 'Windows' }),
      it('background', '显示设置', { kind: 'system', key: 'DisplaySettings', enabled: false, brand: 'Windows' }),
      it('background', '个性化', { kind: 'system', key: 'Personalize', enabled: false, brand: 'Windows' }),
      it('background', 'Git Bash Here', { brand: 'Git', key: 'git_shell', command: '"C:\\Program Files\\Git\\git-bash.exe" --cd="%V"' }),
      it('background', '使用 VS Code 打开', { brand: 'VS Code', key: 'VSCode', enabled: false, command: '"...\\Code.exe" "%V"' }),
    ],

    desktop: [
      it('desktop', '查看', { kind: 'system', locked: true, key: 'view', brand: 'Windows' }),
      it('desktop', '排序方式', { kind: 'system', locked: true, key: 'sortby', brand: 'Windows' }),
      it('desktop', '刷新', { kind: 'system', locked: true, key: 'refresh', brand: 'Windows' }),
      it('desktop', '新建', { kind: 'system', locked: true, key: 'new', brand: 'Windows' }),
      it('desktop', '显示设置', { kind: 'system', key: 'DisplaySettings', brand: 'Windows' }),
      it('desktop', '个性化', { kind: 'system', key: 'Personalize', brand: 'Windows' }),
      it('desktop', '在终端中打开', { kind: 'system', key: 'Windows.Terminal.OpenInTerminal', brand: 'Windows 终端', command: 'wt.exe -d "%V"' }),
    ],

    drive: [
      it('drive', '打开', { kind: 'system', locked: true, key: 'open', brand: 'Windows' }),
      it('drive', '在终端中打开', { kind: 'system', key: 'Windows.Terminal.OpenInTerminal', brand: 'Windows 终端', command: 'wt.exe -d "%V"' }),
      it('drive', '格式化', { kind: 'system', locked: true, key: 'format', brand: 'Windows' }),
      it('drive', 'BitLocker 加密', { kind: 'system', key: 'BitLocker', brand: 'Windows' }),
      it('drive', '优化驱动器', { kind: 'system', key: 'Defrag', enabled: false, brand: 'Windows' }),
      it('drive', '固定到快速访问', { kind: 'system', key: 'pintohome', enabled: false, brand: 'Windows' }),
      it('drive', '扫描病毒', { kind: 'system', key: 'WindowsDefender', brand: 'Windows' }),
      it('drive', '属性', { kind: 'system', locked: true, key: 'properties', brand: 'Windows' }),
    ],

    new: [
      it('new', '文件夹', { kind: 'system', locked: true, registry: 'HKCU\\Software\\Classes\\Directory\\ShellNew', brand: 'Windows' }),
      it('new', '文本文档', { kind: 'system', locked: true, registry: 'HKCU\\Software\\Classes\\.txt\\ShellNew', brand: 'Windows' }),
      it('new', 'BMP 图像', { kind: 'system', locked: true, registry: 'HKCU\\Software\\Classes\\.bmp\\ShellNew', brand: 'Windows' }),
      it('new', '联系人', { kind: 'system', registry: 'HKCU\\Software\\Classes\\.contact\\ShellNew', brand: 'Windows' }),
      it('new', '快捷方式', { kind: 'system', locked: true, registry: 'HKCU\\Software\\Classes\\.lnk\\ShellNew', brand: 'Windows' }),
      it('new', 'WinRAR 压缩文件', { brand: 'WinRAR', registry: 'HKCU\\Software\\Classes\\.rar\\ShellNew' }),
      it('new', '7z 压缩文件', { brand: '7-Zip', registry: 'HKCU\\Software\\Classes\\.7z\\ShellNew', enabled: false }),
      it('new', 'Word 文档', { brand: 'Microsoft Office', registry: 'HKCU\\Software\\Classes\\.docx\\ShellNew' }),
      it('new', 'Excel 工作表', { brand: 'Microsoft Office', registry: 'HKCU\\Software\\Classes\\.xlsx\\ShellNew', enabled: false }),
    ],

    sendto: [
      it('sendto', '蓝牙设备', { kind: 'system', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\Bluetooth File Transfer.lnk', brand: 'Windows' }),
      it('sendto', '压缩(zipped)文件夹', { kind: 'system', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\Compressed (zipped) Folder.lnk', brand: 'Windows' }),
      it('sendto', '桌面快捷方式', { kind: 'system', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\Desktop (create shortcut).lnk', brand: 'Windows' }),
      it('sendto', '邮件收件人', { kind: 'system', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\Mail Recipient.lnk', brand: 'Windows' }),
      it('sendto', '文档', { kind: 'system', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\Documents.lnk', brand: 'Windows' }),
      it('sendto', '传真收件人', { kind: 'system', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\Fax Recipient.lnk', enabled: false, brand: 'Windows' }),
      it('sendto', '便签', { brand: 'Microsoft 便笺', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\便笺.lnk', enabled: false }),
      it('sendto', '迅雷下载', { brand: '迅雷', registry: '%APPDATA%\\Microsoft\\Windows\\SendTo\\迅雷下载.lnk', enabled: false }),
    ],

    openwith: [],

    winx: [
      it('winx', '应用和功能', { kind: 'system', registry: winxPath('AppsAndFeatures.lnk'), brand: 'Windows' }),
      it('winx', '电源选项', { kind: 'system', registry: winxPath('PowerOptions.lnk'), brand: 'Windows' }),
      it('winx', '事件查看器', { kind: 'system', registry: winxPath('EventViewer.lnk'), brand: 'Windows' }),
      it('winx', '系统', { kind: 'system', registry: winxPath('System.lnk'), brand: 'Windows' }),
      it('winx', '设备管理器', { kind: 'system', registry: winxPath('DeviceManager.lnk'), brand: 'Windows' }),
      it('winx', '磁盘管理', { kind: 'system', registry: winxPath('DiskManagement.lnk'), brand: 'Windows' }),
      it('winx', '计算机管理', { kind: 'system', registry: winxPath('ComputerManagement.lnk'), brand: 'Windows' }),
      it('winx', '终端', { kind: 'system', registry: winxPath('Terminal.lnk'), brand: 'Windows 终端' }),
      it('winx', '终端(管理员)', { kind: 'system', registry: winxPath('TerminalAdmin.lnk'), brand: 'Windows 终端' }),
      it('winx', '任务管理器', { kind: 'system', registry: winxPath('TaskManager.lnk'), brand: 'Windows' }),
      it('winx', '文件资源管理器', { kind: 'system', registry: winxPath('FileExplorer.lnk'), brand: 'Windows' }),
      it('winx', '设置', { kind: 'system', registry: winxPath('Settings.lnk'), brand: 'Windows' }),
    ],

    win11: [
      it('win11', '压缩为 ZIP 文件', {
        kind: 'packaged',
        brand: 'Windows',
        pack: 'Microsoft.Windows.Explorer_8wekyb3d8bbwe',
        clsid: '{B8B1D5C4-0F2A-4E9B-9C3D-7A2F1C4E8D31}',
        registry: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\Microsoft.Windows.Explorer_8wekyb3d8bbwe\\Class\\{B8B1D5C4-0F2A-4E9B-9C3D-7A2F1C4E8D31}\\Server',
      }),
      it('win11', '7-Zip 压缩', {
        kind: 'packaged',
        brand: '7-Zip',
        pack: '7zip.7zip_8wekyb3d8bbwe',
        clsid: '{1F2C2C3A-6B1B-4E6F-8A5C-9F0B3E7D2A64}',
        registry: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\7zip.7zip_8wekyb3d8bbwe\\Class\\{1F2C2C3A-6B1B-4E6F-8A5C-9F0B3E7D2A64}\\Server',
      }),
      it('win11', '在终端中打开', {
        kind: 'packaged',
        brand: 'Windows 终端',
        pack: 'Microsoft.WindowsTerminal_8wekyb3d8bbwe',
        clsid: '{D5A2B6E9-3C41-48D7-9F2B-1E6A7C3D4B58}',
        registry: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\Microsoft.WindowsTerminal_8wekyb3d8bbwe\\Class\\{D5A2B6E9-3C41-48D7-9F2B-1E6A7C3D4B58}\\Server',
      }),
      it('win11', '使用 VS Code 打开', {
        kind: 'packaged',
        brand: 'VS Code',
        pack: 'Microsoft.VisualStudioCode_8wekyb3d8bbwe',
        clsid: '{A7E4C1D8-2B95-4F3A-8C6D-5E9B0F2A7C41}',
        registry: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\Microsoft.VisualStudioCode_8wekyb3d8bbwe\\Class\\{A7E4C1D8-2B95-4F3A-8C6D-5E9B0F2A7C41}\\Server',
      }),
      it('win11', '上传到 OneDrive', {
        kind: 'packaged',
        brand: 'OneDrive',
        pack: 'Microsoft.OneDriveSync_8wekyb3d8bbwe',
        clsid: '{C3D8E7A1-5F42-4B9C-A1D3-6B8E2F9047C5}',
        enabled: false,
        registry: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\Microsoft.OneDriveSync_8wekyb3d8bbwe\\Class\\{C3D8E7A1-5F42-4B9C-A1D3-6B8E2F9047C5}\\Server',
      }),
      it('win11', '使用照片编辑', {
        kind: 'packaged',
        brand: 'Microsoft 照片',
        pack: 'Microsoft.Windows.Photos_8wekyb3d8bbwe',
        clsid: '{E2B7A4F3-9D16-4C58-B3A7-0D5F8C1E6A29}',
        enabled: false,
        registry: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\Microsoft.Windows.Photos_8wekyb3d8bbwe\\Class\\{E2B7A4F3-9D16-4C58-B3A7-0D5F8C1E6A29}\\Server',
      }),
    ],

    custom: [
      it('custom', '用 PowerShell 7 打开', {
        kind: 'user',
        brand: 'PowerShell',
        registry: 'HKCU\\Software\\Classes\\*\\shell\\pwsh7',
        command: '"C:\\Program Files\\PowerShell\\7\\pwsh.exe" -NoExit -Command Set-Location "%V"',
      }),
      it('custom', '计算文件哈希 (SHA-256)', {
        kind: 'user',
        brand: '自定义',
        registry: 'HKCU\\Software\\Classes\\*\\shell\\hash256',
        command: '"C:\\Tools\\hash.ps1" "%1"',
      }),
      it('custom', '用 Sublime Text 打开', {
        kind: 'user',
        brand: 'Sublime Text',
        registry: 'HKCU\\Software\\Classes\\*\\shell\\sublime',
        command: '"C:\\Program Files\\Sublime Text\\sublime_text.exe" "%1"',
        enabled: false,
      }),
      it('custom', '发送当前文件到 FTP', {
        kind: 'user',
        brand: '自定义',
        registry: 'HKCU\\Software\\Classes\\*\\shell\\ftpupload',
        command: '"C:\\Tools\\ftp-upload.exe" --path "%1"',
        enabled: false,
      }),
    ],
  };

  // 真实机器上 HKCR 里注册的扩展名有几百种，这里放一份常见目录，界面按类别分组并支持搜索
  const CATALOG = [
    {
      id: 'document',
      name: '文档',
      perceived: 'document',
      items: [
        ['.txt', '文本文档', 'txtfile'],
        ['.md', 'Markdown 文档', 'Markdown'],
        ['.rtf', '写字板文档', 'rtffile'],
        ['.doc', 'Word 97-2003 文档', 'Word.Document.8'],
        ['.docx', 'Word 文档', 'Word.Document.12'],
        ['.dotx', 'Word 模板', 'Word.Template.12'],
        ['.xls', 'Excel 97-2003 工作表', 'Excel.Sheet.8'],
        ['.xlsx', 'Excel 工作表', 'Excel.Sheet.12'],
        ['.xlsm', 'Excel 启用宏的工作簿', 'Excel.SheetMacroEnabled.12'],
        ['.ppt', 'PowerPoint 97-2003 演示文稿', 'PowerPoint.Show.8'],
        ['.pptx', 'PowerPoint 演示文稿', 'PowerPoint.Show.12'],
        ['.pdf', 'PDF 文档', 'AcroExch.Document.DC'],
        ['.epub', 'EPUB 电子书', ''],
        ['.one', 'OneNote 笔记', ''],
        ['.vsdx', 'Visio 绘图', ''],
      ],
    },
    {
      id: 'image',
      name: '图像',
      perceived: 'image',
      items: [
        ['.jpg', 'JPEG 图像', 'jpegfile'],
        ['.jpeg', 'JPEG 图像', 'jpegfile'],
        ['.png', 'PNG 图像', 'pngfile'],
        ['.gif', 'GIF 图像', 'giffile'],
        ['.bmp', 'BMP 图像', 'Paint.Picture'],
        ['.webp', 'WebP 图像', ''],
        ['.avif', 'AVIF 图像', ''],
        ['.tif', 'TIFF 图像', 'TIFImage.Document'],
        ['.heic', 'HEIC 图像', ''],
        ['.svg', 'SVG 矢量图', ''],
        ['.ico', '图标文件', 'icofile'],
        ['.psd', 'Photoshop 文档', 'Photoshop.Image'],
        ['.ai', 'Illustrator 文档', 'Illustrator.Document'],
        ['.raw', 'RAW 照片', ''],
      ],
    },
    {
      id: 'audio',
      name: '音频',
      perceived: 'audio',
      items: [
        ['.mp3', 'MP3 音频', ''],
        ['.flac', 'FLAC 无损音频', ''],
        ['.wav', 'WAV 音频', ''],
        ['.aac', 'AAC 音频', ''],
        ['.m4a', 'M4A 音频', ''],
        ['.ogg', 'OGG 音频', ''],
        ['.wma', 'WMA 音频', ''],
        ['.ape', 'APE 音频', ''],
      ],
    },
    {
      id: 'video',
      name: '视频',
      perceived: 'video',
      items: [
        ['.mp4', 'MP4 视频', 'WMP11.AssocFile.MP4'],
        ['.mkv', 'MKV 视频', ''],
        ['.avi', 'AVI 视频', 'WMP11.AssocFile.AVI'],
        ['.mov', 'QuickTime 视频', ''],
        ['.wmv', 'WMV 视频', 'WMP11.AssocFile.WMV'],
        ['.flv', 'FLV 视频', ''],
        ['.webm', 'WebM 视频', ''],
        ['.m4v', 'M4V 视频', ''],
      ],
    },
    {
      id: 'compressed',
      name: '压缩',
      perceived: 'compressed',
      items: [
        ['.zip', 'ZIP 压缩包', 'CompressedFolder'],
        ['.rar', 'RAR 压缩包', 'WinRAR'],
        ['.7z', '7-Zip 压缩包', '7-Zip.7z'],
        ['.tar', 'TAR 归档', ''],
        ['.gz', 'GZIP 压缩包', ''],
        ['.bz2', 'BZIP2 压缩包', ''],
        ['.xz', 'XZ 压缩包', ''],
        ['.iso', '光盘映像', 'Windows.IsoFile'],
        ['.cab', 'CAB 压缩包', ''],
      ],
    },
    {
      id: 'code',
      name: '代码与配置',
      perceived: '',
      items: [
        ['.js', 'JavaScript 文件', 'JSFile'],
        ['.mjs', 'ES 模块', ''],
        ['.ts', 'TypeScript 文件', ''],
        ['.tsx', 'TypeScript 组件', ''],
        ['.json', 'JSON 文件', ''],
        ['.jsonc', 'JSON 配置', ''],
        ['.xml', 'XML 文档', ''],
        ['.html', 'HTML 文档', 'htmlfile'],
        ['.htm', 'HTML 文档', 'htmlfile'],
        ['.css', '样式表', ''],
        ['.scss', 'SCSS 样式表', ''],
        ['.py', 'Python 脚本', ''],
        ['.c', 'C 源文件', ''],
        ['.h', 'C 头文件', ''],
        ['.cpp', 'C++ 源文件', ''],
        ['.hpp', 'C++ 头文件', ''],
        ['.cs', 'C# 源文件', ''],
        ['.java', 'Java 源文件', ''],
        ['.go', 'Go 源文件', ''],
        ['.rs', 'Rust 源文件', ''],
        ['.php', 'PHP 脚本', ''],
        ['.rb', 'Ruby 脚本', ''],
        ['.sql', 'SQL 脚本', ''],
        ['.yml', 'YAML 配置', ''],
        ['.yaml', 'YAML 配置', ''],
        ['.toml', 'TOML 配置', ''],
        ['.ini', 'INI 配置', ''],
        ['.log', '日志文件', ''],
        ['.bat', '批处理文件', 'batfile'],
        ['.cmd', '命令脚本', 'cmdfile'],
        ['.ps1', 'PowerShell 脚本', ''],
        ['.sh', 'Shell 脚本', ''],
        ['.reg', '注册表脚本', 'regfile'],
      ],
    },
    {
      id: 'system',
      name: '系统',
      perceived: '',
      items: [
        ['.exe', '应用程序', 'exefile'],
        ['.dll', '动态链接库', 'dllfile'],
        ['.sys', '系统驱动', 'sysfile'],
        ['.msi', 'Windows 安装程序', 'Msi.Package'],
        ['.lnk', '快捷方式', 'lnkfile'],
        ['.url', '网址快捷方式', 'InternetShortcut'],
        ['.vbs', 'VBScript 脚本', 'VBSFile'],
      ],
    },
    {
      id: 'other',
      name: '其他',
      perceived: '',
      items: [
        ['.torrent', '种子文件', ''],
        ['.apk', 'Android 安装包', ''],
        ['.ipa', 'iOS 应用包', ''],
        ['.dmg', 'macOS 磁盘映像', ''],
        ['.bin', '二进制文件', ''],
        ['.dat', '数据文件', ''],
        ['.ttf', 'TrueType 字体', 'fontfile'],
        ['.otf', 'OpenType 字体', 'fontfile'],
      ],
    },
  ];

  const variants = [{ id: 'all', ext: '*', label: '所有文件', progid: '*', perceived: '', category: '范围', categoryKey: 'all' }];
  CATALOG.forEach((cat) => {
    cat.items.forEach(([ext, label, progid]) => {
      variants.push({
        id: ext.slice(1),
        ext,
        label,
        progid,
        perceived: cat.perceived,
        category: cat.name,
        categoryKey: cat.id,
      });
    });
  });

  const byPerceived = (perceived) => `SystemFileAssociations\\${perceived}`;
  const byProgid = (progid) => `HKCU\\Software\\Classes\\${progid}\\shell`;
  const openWithReg = (ext, exe) => `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\${ext}\\OpenWithList\\${exe}`;

  // 按格式注册的菜单项：perceived 为感知类型层，format 为该格式的 ProgID 层
  const featuredTyped = {
    file: {
      txt: {
        format: [
          it('file', '使用 Notepad++ 编辑', { key: 'Notepad++', root: byProgid('txtfile'), brand: 'Notepad++', command: '"C:\\Program Files\\Notepad++\\notepad++.exe" "%1"' }),
          it('file', '用 Sublime Text 打开', { key: 'Sublime', root: byProgid('txtfile'), brand: 'Sublime Text', enabled: false, command: '"...\\sublime_text.exe" "%1"' }),
          it('file', '用 PowerShell 7 运行', { kind: 'user', key: 'pwsh7_run', root: byProgid('txtfile'), brand: 'PowerShell', command: '"...\\pwsh.exe" -NoExit -File "%1"' }),
        ],
      },
      md: {
        format: [
          it('file', '在 Typora 中打开', { key: 'Typora', root: byProgid('Markdown'), brand: 'Typora', command: '"...\\Typora.exe" "%1"' }),
          it('file', '用 VS Code 编辑', { key: 'VSCode', root: byProgid('Markdown'), brand: 'VS Code', enabled: false }),
          it('file', '导出为 HTML', { kind: 'user', key: 'md2html', root: byProgid('Markdown'), brand: '自定义', enabled: false }),
        ],
      },
      jpg: {
        perceived: [
          it('file', '设为桌面背景', { kind: 'system', key: 'setdesktopwallpaper', root: `HKCU\\Software\\Classes\\${byPerceived('image')}`, brand: 'Windows' }),
          it('file', '向右旋转', { kind: 'system', key: 'rotate', root: `HKCU\\Software\\Classes\\${byPerceived('image')}`, brand: 'Windows' }),
          it('file', '使用照片编辑', { kind: 'packaged', key: 'EditWithPhotos', root: `HKCU\\Software\\Classes\\${byPerceived('image')}`, brand: 'Microsoft 照片', enabled: false }),
        ],
        format: [
          it('file', '使用 Photoshop 编辑', { key: 'Photoshop.Edit', root: byProgid('jpegfile'), brand: 'Photoshop', command: '"...\\Photoshop.exe" "%1"' }),
          it('file', '用「画图」编辑', { kind: 'system', key: 'PaintEdit', root: byProgid('jpegfile'), brand: 'Windows' }),
          it('file', '转换为 WebP', { kind: 'user', key: 'to_webp', root: byProgid('jpegfile'), brand: '自定义', enabled: false }),
        ],
      },
      png: {
        perceived: [
          it('file', '设为桌面背景', { kind: 'system', key: 'setdesktopwallpaper', root: `HKCU\\Software\\Classes\\${byPerceived('image')}`, brand: 'Windows' }),
          it('file', '向右旋转', { kind: 'system', key: 'rotate', root: `HKCU\\Software\\Classes\\${byPerceived('image')}`, brand: 'Windows' }),
        ],
        format: [
          it('file', '使用 Photoshop 编辑', { key: 'Photoshop.Edit', root: byProgid('pngfile'), brand: 'Photoshop' }),
          it('file', '转换为 JPG', { kind: 'user', key: 'to_jpg', root: byProgid('pngfile'), brand: '自定义', enabled: false }),
        ],
      },
      psd: {
        perceived: [
          it('file', '向右旋转', { kind: 'system', key: 'rotate', root: `HKCU\\Software\\Classes\\${byPerceived('image')}`, brand: 'Windows', enabled: false }),
        ],
        format: [
          it('file', '在 Photoshop 中打开', { key: 'open', root: byProgid('Photoshop.Image'), brand: 'Photoshop' }),
          it('file', '导出为 PNG', { kind: 'user', key: 'export_png', root: byProgid('Photoshop.Image'), brand: '自定义', enabled: false }),
        ],
      },
      zip: {
        perceived: [
          it('file', '全部解压缩', { kind: 'system', key: 'extract', root: `HKCU\\Software\\Classes\\${byPerceived('compressed')}`, brand: 'Windows' }),
          it('file', '扫描压缩包', { kind: 'system', key: 'scan', root: `HKCU\\Software\\Classes\\${byPerceived('compressed')}`, brand: 'Windows', enabled: false }),
        ],
        format: [
          it('file', '用 7-Zip 解压到', { key: '7zip.extract', root: byProgid('CompressedFolder'), brand: '7-Zip', command: '"...\\7zFM.exe" x "%1"' }),
          it('file', '用 WinRAR 解压到', { key: 'WinRAR.extract', root: byProgid('CompressedFolder'), brand: 'WinRAR', enabled: false }),
        ],
      },
      rar: {
        perceived: [
          it('file', '扫描压缩包', { kind: 'system', key: 'scan', root: `HKCU\\Software\\Classes\\${byPerceived('compressed')}`, brand: 'Windows', enabled: false }),
        ],
        format: [
          it('file', '解压到当前文件夹', { key: 'extract', root: byProgid('WinRAR'), brand: 'WinRAR' }),
          it('file', '解压到单独文件夹', { key: 'extractto', root: byProgid('WinRAR'), brand: 'WinRAR' }),
          it('file', '添加到压缩文件', { key: 'add', root: byProgid('WinRAR'), brand: 'WinRAR', enabled: false }),
        ],
      },
      docx: {
        format: [
          it('file', '使用 WPS Office 打开', { key: 'WPS.Open', root: byProgid('Word.Document.12'), brand: 'WPS Office', command: '"...\\wps.exe" "%1"' }),
          it('file', '用 Word 打开', { kind: 'system', key: 'open', root: byProgid('Word.Document.12'), brand: 'Microsoft Office' }),
          it('file', '转换为 PDF', { kind: 'user', key: 'to_pdf', root: byProgid('Word.Document.12'), brand: '自定义', enabled: false }),
        ],
      },
      pdf: {
        format: [
          it('file', '在 Microsoft Edge 中打开', { kind: 'system', key: 'Edge.Open', root: byProgid('AcroExch.Document.DC'), brand: 'Microsoft Edge' }),
          it('file', '使用 Acrobat 编辑', { key: 'Acrobat.Edit', root: byProgid('AcroExch.Document.DC'), brand: 'Adobe Acrobat' }),
          it('file', '合并 PDF', { kind: 'user', key: 'merge', root: byProgid('AcroExch.Document.DC'), brand: '自定义', enabled: false }),
          it('file', '提取页面为图片', { kind: 'user', key: 'extract_pages', root: byProgid('AcroExch.Document.DC'), brand: '自定义', enabled: false }),
        ],
      },
      mp4: {
        perceived: [
          it('file', '添加到播放列表', { kind: 'system', key: 'enqueue', root: `HKCU\\Software\\Classes\\${byPerceived('video')}`, brand: 'Windows', enabled: false }),
        ],
        format: [
          it('file', '使用 PotPlayer 播放', { key: 'PotPlayer', root: byProgid('WMP11.AssocFile.MP4'), brand: 'PotPlayer', command: '"...\\PotPlayerMini64.exe" "%1"' }),
          it('file', '用 VLC 播放', { key: 'VLC', root: byProgid('WMP11.AssocFile.MP4'), brand: 'VLC', enabled: false }),
          it('file', '生成缩略图', { kind: 'user', key: 'thumb', root: byProgid('WMP11.AssocFile.MP4'), brand: '自定义', enabled: false }),
        ],
      },
    },

    openwith: {
      txt: {
        format: [
          it('openwith', '记事本', { kind: 'system', registry: openWithReg('.txt', 'notepad.exe'), brand: 'Windows' }),
          it('openwith', 'Visual Studio Code', { registry: openWithReg('.txt', 'Code.exe'), brand: 'VS Code' }),
          it('openwith', 'Notepad++', { registry: openWithReg('.txt', 'notepad++.exe'), brand: 'Notepad++' }),
          it('openwith', 'Sublime Text', { registry: openWithReg('.txt', 'sublime_text.exe'), brand: 'Sublime Text', enabled: false }),
          it('openwith', 'Windows PowerShell ISE', { kind: 'system', registry: openWithReg('.txt', 'PowerShell_ISE.exe'), brand: 'Windows', enabled: false }),
        ],
      },
      md: {
        format: [
          it('openwith', '记事本', { kind: 'system', registry: openWithReg('.md', 'notepad.exe'), brand: 'Windows' }),
          it('openwith', 'Visual Studio Code', { registry: openWithReg('.md', 'Code.exe'), brand: 'VS Code' }),
          it('openwith', 'Typora', { registry: openWithReg('.md', 'Typora.exe'), brand: 'Typora' }),
          it('openwith', 'MarkText', { registry: openWithReg('.md', 'marktext.exe'), brand: 'MarkText', enabled: false }),
        ],
      },
      jpg: {
        format: [
          it('openwith', '照片', { kind: 'system', registry: openWithReg('.jpg', 'Microsoft.Photos.exe'), brand: 'Windows' }),
          it('openwith', '画图', { kind: 'system', registry: openWithReg('.jpg', 'mspaint.exe'), brand: 'Windows' }),
          it('openwith', 'Adobe Photoshop', { registry: openWithReg('.jpg', 'Photoshop.exe'), brand: 'Photoshop' }),
          it('openwith', 'Microsoft Edge', { kind: 'system', registry: openWithReg('.jpg', 'msedge.exe'), brand: 'Microsoft Edge', enabled: false }),
        ],
      },
      png: {
        format: [
          it('openwith', '照片', { kind: 'system', registry: openWithReg('.png', 'Microsoft.Photos.exe'), brand: 'Windows' }),
          it('openwith', '画图', { kind: 'system', registry: openWithReg('.png', 'mspaint.exe'), brand: 'Windows' }),
          it('openwith', 'Adobe Photoshop', { registry: openWithReg('.png', 'Photoshop.exe'), brand: 'Photoshop' }),
        ],
      },
      psd: {
        format: [
          it('openwith', 'Adobe Photoshop', { registry: openWithReg('.psd', 'Photoshop.exe'), brand: 'Photoshop' }),
          it('openwith', 'GIMP', { registry: openWithReg('.psd', 'gimp-2.10.exe'), brand: 'GIMP', enabled: false }),
        ],
      },
      zip: {
        format: [
          it('openwith', '文件资源管理器', { kind: 'system', registry: openWithReg('.zip', 'explorer.exe'), brand: 'Windows' }),
          it('openwith', 'WinRAR', { registry: openWithReg('.zip', 'WinRAR.exe'), brand: 'WinRAR' }),
          it('openwith', '7-Zip', { registry: openWithReg('.zip', '7zFM.exe'), brand: '7-Zip' }),
          it('openwith', 'Bandizip', { registry: openWithReg('.zip', 'Bandizip.exe'), brand: 'Bandizip', enabled: false }),
        ],
      },
      rar: {
        format: [
          it('openwith', 'WinRAR', { registry: openWithReg('.rar', 'WinRAR.exe'), brand: 'WinRAR' }),
          it('openwith', '7-Zip', { registry: openWithReg('.rar', '7zFM.exe'), brand: '7-Zip' }),
          it('openwith', 'Bandizip', { registry: openWithReg('.rar', 'Bandizip.exe'), brand: 'Bandizip', enabled: false }),
        ],
      },
      docx: {
        format: [
          it('openwith', 'Word', { kind: 'system', registry: openWithReg('.docx', 'WINWORD.EXE'), brand: 'Microsoft Office' }),
          it('openwith', 'WPS Office', { registry: openWithReg('.docx', 'wps.exe'), brand: 'WPS Office' }),
          it('openwith', 'LibreOffice Writer', { registry: openWithReg('.docx', 'soffice.exe'), brand: 'LibreOffice', enabled: false }),
        ],
      },
      pdf: {
        format: [
          it('openwith', 'Microsoft Edge', { kind: 'system', registry: openWithReg('.pdf', 'msedge.exe'), brand: 'Microsoft Edge' }),
          it('openwith', 'Adobe Acrobat', { registry: openWithReg('.pdf', 'Acrobat.exe'), brand: 'Adobe Acrobat' }),
          it('openwith', 'Foxit Reader', { registry: openWithReg('.pdf', 'FoxitReader.exe'), brand: 'Foxit', enabled: false }),
        ],
      },
      mp4: {
        format: [
          it('openwith', '媒体播放器', { kind: 'system', registry: openWithReg('.mp4', 'wmplayer.exe'), brand: 'Windows' }),
          it('openwith', 'PotPlayer', { registry: openWithReg('.mp4', 'PotPlayerMini64.exe'), brand: 'PotPlayer' }),
          it('openwith', 'VLC', { registry: openWithReg('.mp4', 'vlc.exe'), brand: 'VLC', enabled: false }),
        ],
      },
    },
  };

  // 未单独编写的格式按类别套模板，真实实现里这些条目来自扫描 HKCR 与已安装程序
  const SYNTH_PERCEIVED = {
    document: [['打印', 'Windows', 'print', true]],
    image: [
      ['设为桌面背景', 'Windows', 'setdesktopwallpaper', true],
      ['向右旋转', 'Windows', 'rotate', true],
    ],
    audio: [['添加到播放列表', 'Windows', 'enqueue', false]],
    video: [['添加到播放列表', 'Windows', 'enqueue', false]],
    compressed: [
      ['全部解压缩', 'Windows', 'extract', true],
      ['扫描压缩包', 'Windows', 'scan', false],
    ],
  };

  const SYNTH_FORMAT = {
    document: [
      ['使用 WPS Office 打开', 'WPS Office', 'WPS.Open', 'thirdparty', true],
      ['导出为 PDF', '自定义', 'export_pdf', 'user', false],
    ],
    image: [
      ['使用 Photoshop 编辑', 'Photoshop', 'Photoshop.Edit', 'thirdparty', true],
      ['用「画图」编辑', 'Windows', 'PaintEdit', 'system', true],
      ['转换为 WebP', '自定义', 'to_webp', 'user', false],
    ],
    audio: [
      ['添加到 Foobar2000 播放列表', 'Foobar2000', 'fb2k.enqueue', 'thirdparty', true],
      ['用 Audacity 编辑', 'Audacity', 'Audacity.Edit', 'thirdparty', false],
    ],
    video: [
      ['使用 PotPlayer 播放', 'PotPlayer', 'PotPlayer.Play', 'thirdparty', true],
      ['用 VLC 播放', 'VLC', 'VLC.Play', 'thirdparty', false],
    ],
    compressed: [
      ['用 7-Zip 解压到', '7-Zip', '7zip.extract', 'thirdparty', true],
      ['用 WinRAR 解压到', 'WinRAR', 'WinRAR.extract', 'thirdparty', false],
      ['校验压缩包', '自定义', 'verify', 'user', false],
    ],
    code: [
      ['用 VS Code 打开', 'VS Code', 'VSCode', 'thirdparty', true],
      ['用 Notepad++ 编辑', 'Notepad++', 'Notepad++', 'thirdparty', true],
      ['用 PowerShell 7 运行', 'PowerShell', 'pwsh7', 'user', false],
    ],
    system: [
      ['用 7-Zip 打开', '7-Zip', '7zip.open', 'thirdparty', false],
      ['计算文件哈希', '自定义', 'hash', 'user', false],
    ],
    other: [['用 7-Zip 打开', '7-Zip', '7zip.open', 'thirdparty', false]],
  };

  const SYNTH_OPENWITH = {
    document: [
      ['Word', 'Microsoft Office', 'WINWORD.EXE', true],
      ['WPS Office', 'WPS Office', 'wps.exe', true],
      ['LibreOffice Writer', 'LibreOffice', 'soffice.exe', false],
    ],
    image: [
      ['照片', 'Windows', 'Microsoft.Photos.exe', true],
      ['画图', 'Windows', 'mspaint.exe', true],
      ['Adobe Photoshop', 'Photoshop', 'Photoshop.exe', true],
      ['Microsoft Edge', 'Microsoft Edge', 'msedge.exe', false],
    ],
    audio: [
      ['媒体播放器', 'Windows', 'wmplayer.exe', true],
      ['PotPlayer', 'PotPlayer', 'PotPlayerMini64.exe', true],
      ['Foobar2000', 'Foobar2000', 'foobar2000.exe', false],
    ],
    video: [
      ['媒体播放器', 'Windows', 'wmplayer.exe', true],
      ['PotPlayer', 'PotPlayer', 'PotPlayerMini64.exe', true],
      ['VLC', 'VLC', 'vlc.exe', false],
    ],
    compressed: [
      ['文件资源管理器', 'Windows', 'explorer.exe', true],
      ['WinRAR', 'WinRAR', 'WinRAR.exe', true],
      ['7-Zip', '7-Zip', '7zFM.exe', true],
      ['Bandizip', 'Bandizip', 'Bandizip.exe', false],
    ],
    code: [
      ['Visual Studio Code', 'VS Code', 'Code.exe', true],
      ['Notepad++', 'Notepad++', 'notepad++.exe', true],
      ['记事本', 'Windows', 'notepad.exe', true],
    ],
    system: [
      ['文件资源管理器', 'Windows', 'explorer.exe', true],
      ['7-Zip', '7-Zip', '7zFM.exe', false],
    ],
    other: [
      ['文件资源管理器', 'Windows', 'explorer.exe', true],
      ['7-Zip', '7-Zip', '7zFM.exe', false],
    ],
  };

  function buildFileItems(v) {
    const seenRoot = `HKCU\\Software\\Classes\\SystemFileAssociations\\${v.perceived}`;
    const formatRoot = v.progid ? byProgid(v.progid) : `HKCU\\Software\\Classes\\${v.ext}\\shell`;
    const perceived = (SYNTH_PERCEIVED[v.categoryKey] || []).map(([name, brand, key, enabled]) =>
      it('file', name, { kind: 'system', key, root: seenRoot, brand, enabled })
    );
    const format = (SYNTH_FORMAT[v.categoryKey] || []).map(([name, brand, key, kind, enabled]) =>
      it('file', name, { kind, key, root: formatRoot, brand, enabled })
    );
    return { perceived, format };
  }

  function buildOpenWithItems(v) {
    return {
      format: (SYNTH_OPENWITH[v.categoryKey] || []).map(([name, brand, exe, enabled]) =>
        it('openwith', name, { registry: openWithReg(v.ext, exe), brand, enabled })
      ),
    };
  }

  const typed = { file: { ...featuredTyped.file }, openwith: { ...featuredTyped.openwith } };
  variants.forEach((v) => {
    if (v.id === 'all') return;
    if (!typed.file[v.id]) typed.file[v.id] = buildFileItems(v);
    if (!typed.openwith[v.id]) typed.openwith[v.id] = buildOpenWithItems(v);
  });

  scopes.find((s) => s.id === 'file').variants = variants;
  scopes.find((s) => s.id === 'file').inheritGlobal = true;
  scopes.find((s) => s.id === 'openwith').variants = variants.filter((v) => v.id !== 'all');
  scopes.find((s) => s.id === 'openwith').inheritGlobal = false;

  const review = [
    {
      id: 'rv-1',
      name: '上传至夸克网盘',
      brand: '夸克网盘',
      detected: '3 分钟前',
      origin: 'QuarkCloudDrive.exe',
      registry: 'HKCU\\Software\\Classes\\*\\shell\\QuarkUpload',
      action: '已安全禁用',
    },
    {
      id: 'rv-2',
      name: 'WPS Office 打开',
      brand: 'WPS Office',
      detected: '18 分钟前',
      origin: 'wpsupdate.exe',
      registry: 'HKCU\\Software\\Classes\\.docx\\shell\\WPS.Open',
      action: '已安全禁用',
    },
    {
      id: 'rv-3',
      name: '添加到 7-Zip 压缩包',
      brand: 'NanaZip',
      detected: '1 小时前',
      origin: 'NanaZip.exe',
      registry: 'HKCU\\Software\\Classes\\*\\shell\\NanaZip.Compress',
      action: '已安全禁用',
    },
  ];

  const enhances = [
    {
      id: 'en-classic',
      title: '使用经典完整右键菜单',
      desc: '在文件资源管理器中恢复 Windows 10 风格的完整级联菜单，不再需要先点「显示更多选项」。',
      icon: 'i-list',
      on: true,
      path: 'HKCU\\Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\InprocServer32',
    },
    {
      id: 'en-shift',
      title: 'Shift 右键直接展开完整菜单',
      desc: '保留 Win11 新式一级菜单，按住 Shift 右键时直接显示完整菜单，两者共存。',
      icon: 'i-sliders',
      on: true,
      path: 'HKCU\\Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\Shift',
    },
    {
      id: 'en-hover',
      title: '悬停自动展开「显示更多选项」',
      desc: '鼠标停留在「显示更多选项」上约 400 毫秒后自动展开，减少一次点击。',
      icon: 'i-sparkle',
      on: false,
      path: 'HKCU\\Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\Hover',
    },
    {
      id: 'en-more',
      title: '移除一级菜单的「显示更多选项」',
      desc: '经典菜单模式下该入口已无作用，隐藏它可以让菜单更干净。',
      icon: 'i-trash',
      on: false,
      path: 'HKCU\\Software\\Classes\\PackagedCom\\Package\\Microsoft.Windows.Explorer_8wekyb3d8bbwe\\Class\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}',
    },
    {
      id: 'en-toolbar',
      title: '恢复 Windows 10 资源管理器工具栏',
      desc: '用旧的命令栏替换 Win11 的新式工具栏，提供完整的「查看」「排序」下拉。',
      icon: 'i-desktop',
      on: false,
      path: 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\UseWin10Toolbar',
    },
    {
      id: 'en-motion',
      title: '关闭菜单展开动画',
      desc: '去掉菜单淡入与位移动画，降低低配设备上的拖影，操作反馈更直接。',
      icon: 'i-refresh',
      on: true,
      path: 'HKCU\\Control Panel\\Desktop\\UserPreferencesMask\\MenuAnimation',
    },
  ];

  const rules = [
    { id: 'r1', title: '让「发送到」按名称排序', desc: '对 SendTo 目录的快捷方式按字母序重排，避免新装软件打乱顺序。', on: true },
    { id: 'r2', title: '把「打开方式」固定到菜单顶部', desc: '把该项的 Position 设为 Top，常用入口不再被第三方项挤到下面。', on: false },
    { id: 'r3', title: '隐藏「此电脑」中的六个系统文件夹', desc: '去掉 3D 对象、下载、音乐等文件夹在「此电脑」中的显示。', on: false },
    { id: 'r4', title: '禁止自动添加「固定到快速访问」', desc: '阻止资源管理器在右键文件夹时写入快速访问入口。', on: true },
    { id: 'r5', title: '禁用「新建」子菜单滚动', desc: '条目过多时直接展开全部，不出现上下滚动箭头。', on: false },
    { id: 'r6', title: '移除 OneDrive 的右键入口', desc: '隐藏 OneDrive 在一级菜单与文件菜单中的两个入口，不影响同步。', on: false },
    { id: 'r7', title: '屏蔽 UWP 应用的「共享」项', desc: '隐藏由打包应用注册的共享入口，减少一级菜单长度。', on: true },
    { id: 'r8', title: '把菜单文字改为系统默认字体', desc: '去掉部分软件写入的自定义字体，统一跟随 Segoe UI 与缩放比例。', on: false },
  ];

  const featuredIds = Object.keys(featuredTyped.file);

  return { scopes, items, typed, variants, featuredIds, review, enhances, rules, levels };
})();
