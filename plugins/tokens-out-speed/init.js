// Desktop background. The native composer now owns speed and context metrics.
const plugin = require("@opencode/plugin")
const ui = require("@opencode/ui")

module.exports = plugin.defineWindow((ctx) => {
  const { Store, Images, Toast, Layout, Workspace, App, Process } = ctx.services

  /** 持久化配置：图片路径 + 不透明度（全部窗口共享） */
  const bgStore = Store.Value("background", {
    image: "",
    name: "",
    opacity: 0.35,
    revision: "",
    migration: null,
  })
  const OPACITY_STEPS = [5, 10, 15, 20, 25, 30, 35, 40, 50, 60, 70, 80, 90, 100]
  const MAX_BACKGROUND_IMAGE_SIZE = 2048
  const pluginDataDir = App.PluginDataDir()

  // Import the existing preference once. A cleared image must stay cleared.
  if (!bgStore.Get().image && !bgStore.Get().initialized) {
    task.spawn(async () => {
      const raw = await App.ReadDataFileAsync("initial-background.json")
      if (!raw) return
      const seed = JSON.parse(raw)
      const current = bgStore.Get()
      if (current.initialized || current.image || !seed.image) return
      bgStore.Set({ ...current, image: seed.image, name: seed.name, opacity: seed.opacity,
        initialized: true, revision: newImageRevision() })
    })
  }

  function newImageRevision() {
    return Date.now().toString(36) + "-" + Math.random().toString(36).slice(2, 8)
  }

  // 图片路径 -> 可显示的 src：绝对路径走服务器 /api/fs/read（主目录/工作区内可读）
  function bgSrc(path, revision) {
    if (!path) return ""
    const source = localFilePath(path)
    if (/^(data:|https?:)/i.test(source)) return source
    const cacheKey = revision || "legacy"
    return "/api/fs/read/" + encodeURIComponent(source) + "?v=" + encodeURIComponent(cacheKey)
  }

  const fileBase = (p) => {
    if (!p) return ""
    const i = Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\"))
    return i >= 0 ? p.slice(i + 1) : p
  }

  const fileExt = (p) => {
    const b = fileBase(p)
    const i = b.lastIndexOf(".")
    return i > 0 ? b.slice(i).toLowerCase() : ".jpg"
  }

  const isManagedImage = (p) =>
    !!p && (p === pluginDataDir || p.startsWith(pluginDataDir + "/") || p.startsWith(pluginDataDir + "\\"))

  const localFilePath = (p) => {
    if (!p) return ""
    if (!p.startsWith("file:")) return p
    const raw = p.startsWith("file://") ? p.slice(7) : p.slice(5)
    try {
      return decodeURIComponent(raw)
    } catch {
      return raw
    }
  }

  const imageCanBeCopied = (p) => {
    const local = localFilePath(p)
    return !!local && !/^(data:|https?:)/i.test(local) && !isManagedImage(local)
  }

  /**
   * 把任意位置的图片复制到插件数据目录（在用户主目录下，服务器可读且不会被清理）。
   * 系统文件选择器（如从“照片”拖入）常给出临时目录路径，直接读会失败。
   */
  const runProcess = async (program, args) => {
    const res = await Process.RunAsync({ program, args, timeout: 15 })
    if (!res.ok) throw new Error(res.stderr || res.error || program + " failed")
    return res
  }

  async function copyToDataDir(src) {
    const source = localFilePath(src)
    const ext = /\.(png|jpe?g|webp|gif|bmp|avif)$/i.test(source) ? fileExt(source) : ".jpg"
    const dest = pluginDataDir + "/background" + ext
    const temp = pluginDataDir + "/.background-copy-" + newImageRevision() + ext
    const win = App.Platform === "windows"
    if (win) {
      await runProcess("cmd", ["/c", "mkdir", '"' + pluginDataDir + '"']).catch(() => {})
      await runProcess("cmd", ["/c", "copy", "/Y", '"' + source + '"', '"' + temp + '"'])
      await runProcess("cmd", ["/c", "move", "/Y", '"' + temp + '"', '"' + dest + '"'])
    } else {
      await runProcess("mkdir", ["-p", pluginDataDir])
      await runProcess("cp", [source, temp])
      await runProcess("mv", [temp, dest])
    }
    return dest
  }

  let migrationInFlight = false
  let migrationQueued = false

  function requestBackgroundMigration(source) {
    if (migrationInFlight || migrationQueued || !imageCanBeCopied(source)) return
    migrationQueued = true
    task.defer(() => {
      migrationQueued = false
      scheduleBackgroundMigration(source)
    })
  }

  function scheduleBackgroundMigration(source) {
    if (migrationInFlight || !imageCanBeCopied(source)) return

    const current = bgStore.Get()
    const marker = current.migration
    if (current.image !== source) return
    if (marker && marker.source === source) {
      const pending = marker.state === "pending" && Date.now() - (marker.startedAt || 0) < 30000
      if (pending || marker.state === "done" || marker.state === "failed") return
    }

    const token = newImageRevision()
    migrationInFlight = true
    bgStore.Set({
      ...current,
      migration: { source, state: "pending", token, startedAt: Date.now() },
    })

    task.spawn(async () => {
      try {
        // 让多个窗口的 Store 写入先完成传播，再次核对令牌，只有一个窗口继续复制。
        await task.wait(0.05)
        const latest = bgStore.Get()
        if (latest.image !== source || latest.migration?.token !== token) return
        const stable = await copyToDataDir(source)
        const afterCopy = bgStore.Get()
        if (afterCopy.image !== source || afterCopy.migration?.token !== token) return
        bgStore.Set({
          ...afterCopy,
          image: stable,
          name: afterCopy.name || fileBase(source),
          revision: newImageRevision(),
          migration: { source, target: stable, state: "done", token },
        })
        Toast.Info("背景图片已迁移到存储目录")
      } catch {
        const failed = bgStore.Get()
        if (failed.image === source && failed.migration?.token === token) {
          bgStore.Set({
            ...failed,
            migration: { source, state: "failed", token },
          })
        }
      } finally {
        migrationInFlight = false
      }
    })
  }

  function retryImage() {
    const current = bgStore.Get()
    if (!current.image) return
    bgStore.Set({
      ...current,
      revision: newImageRevision(),
      migration: imageCanBeCopied(current.image)
        ? { source: current.image, state: "retry" }
        : null,
    })
  }

  function loadBackgroundImage(bg) {
    if (!bg.image) return null
    const src = bgSrc(bg.image, bg.revision)
    const image = Images.Load(src, { maxSize: MAX_BACKGROUND_IMAGE_SIZE })
    const state = Images.State(image)
    if (state.status === "failed") requestBackgroundMigration(bg.image)
    return { src, image, state }
  }

  const imageVersion = (bg, loaded) =>
    bgStore.Version() + ":" + bg.revision + ":" + loaded.state.status + ":" + (loaded.state.error || "")

  async function pickImage() {
    try {
      const picked = await Workspace.PickFileAsync({
        title: "选择背景图片",
        extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif"],
      })
      if (!picked || !picked.length) return
      const path = picked[0]
      bgStore.Set({
        ...bgStore.Get(),
        image: path,
        initialized: true,
        name: fileBase(path),
        revision: newImageRevision(),
        migration: null,
      })
    } catch (e) {
      Toast.Error("无法使用该图片", String(e && e.message || e))
    }
  }

  function clearImage() {
    bgStore.Set({ ...bgStore.Get(), initialized: true, image: "", name: "", revision: "", migration: null })
  }

  ctx.AddCommand({
    id: "background.choose",
    title: "背景图片：选择图片…",
    description: "选一张本地图片作为窗口背景",
    keywords: "background image 背景图片 wallpaper 壁纸",
    section: "general",
    run: () => {
      task.spawn(pickImage)
    },
  })
  ctx.AddCommand({
    id: "background.clear",
    title: "背景图片：移除",
    keywords: "background 背景图片 移除",
    section: "general",
    run: () => clearImage(),
  })
  ctx.AddCommand({
    id: "background.settings",
    title: "背景图片：打开设置",
    keywords: "background 背景图片 设置 settings",
    section: "general",
    run: () => Layout.OpenSettings("background"),
  })

  // 设置页：缩略图预览（不显示长路径）+ 不透明度
  ctx.AddSettingsPage({
    id: "background",
    title: "背景图片",
    description: "给整个窗口铺一张自定义图片，不透明度可调",
    entries: [
      {
        id: "image",
        title: "选择背景图片",
        description: "选一张本地图片作为窗口背景",
        keywords: "background image 背景图片",
      },
      {
        id: "opacity",
        title: "背景不透明度",
        description: "数值越大背景越明显",
        keywords: "opacity 透明度",
      },
    ],
    render: (view, props) => {
      const bg = bgStore.Get()
      const loaded = loadBackgroundImage(bg)
      const version = loaded ? imageVersion(bg, loaded) : String(bgStore.Version())
      return view.Memo("bg-settings", version, () => {
        const current = bgStore.Get()
        const hasImage = !!current.image
        const status = loaded ? loaded.state.status : null
        const migrating = current.migration && current.migration.state === "pending"
        const desc = !hasImage
          ? "未设置"
          : status === "failed"
            ? migrating && imageCanBeCopied(current.image)
              ? "直接读取失败，正在复制到存储目录…"
              : "图片加载失败：请重新选择或重试"
            : status === "loading"
              ? "加载中…"
              : current.name || fileBase(current.image)

        // 缩略图预览替代长路径
        const preview = hasImage
          ? ui.image({ key: "thumb", src: loaded.src, image: loaded.image, w: 28, h: 28, radius: 6, fit: "cover", label: "背景预览" })
          : ui.text("未设置", { size: 12, color: "text-weaker" })

        return ui.settingsList({}, [
          ui.settingsRow(
            {
              id: "image",
              title: "背景图片",
              description: desc,
            },
            ui.row({ gap: 8, align: "center" }, [
              preview,
              ui.button({
                key: "pick",
                text: "选择图片…",
                size: "small",
                onPress: view.Handler(() => {
                  task.spawn(pickImage)
                }),
              }),
              hasImage
                ? ui.button({
                    key: "retry",
                    text: "重试",
                    size: "small",
                    onPress: view.Handler(() => retryImage()),
                  })
                : null,
              hasImage
                ? ui.button({
                    key: "clear",
                    text: "移除",
                    variant: "danger",
                    size: "small",
                    onPress: view.Handler(() => clearImage()),
                  })
                : null,
            ]),
          ),
          ui.settingsRow(
            {
              id: "opacity",
              title: "不透明度",
              description: "数值越大背景越明显",
            },
            ui.select({
              key: "opacity-select",
              options: OPACITY_STEPS.map((n) => ({ value: String(n), label: n + "%" })),
              value: String(Math.round(current.opacity * 100)),
              onChange: view.Handler((e) => {
                const v = Number(e.value)
                if (v > 0) bgStore.Set({ ...bgStore.Get(), opacity: v / 100 })
              }),
              label: "背景不透明度",
            }),
          ),
        ])
      })
    },
  })

  // 全窗口背景层：window.overlay 槽位，铺满窗口，不拦截指针（无任何交互）
  ctx.AddSlot({
    id: "background",
    at: "window.overlay",
    render: (view, props) => {
      const bg = bgStore.Get()
      if (!bg.image) return null
      const loaded = loadBackgroundImage(bg)
      return view.Memo("bg-overlay", imageVersion(bg, loaded), () => {
        const current = bgStore.Get()
        if (!current.image) return null
        return ui.box(
          { pin: { left: 0, top: 0, right: 0, bottom: 0 }, opacity: current.opacity },
          [
            loaded.state.status === "loaded"
              ? ui.image({ key: "bg", src: loaded.src, image: loaded.image, w: "full", h: "full", fit: "cover" })
              : null,
          ],
        )
      })
    },
  })
})
