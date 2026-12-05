import AppKit
import FiberBridge

@objc @implementation extension FiberWindowFactory {
  class func window(
    withFrame frame: NSRect, actions: any FiberWindowActions,
    tabIndex: any FiberTabIndex, incognito: Bool
  ) -> any FiberWindow {
    BrowserWindowController(
      frame: frame, actions: actions, tabIndex: tabIndex,
      isIncognito: incognito)
  }

  class func startupWindow(withFrame frame: NSRect) -> any FiberWindow {
    let controller = BrowserWindowController(
      frame: frame, actions: nil, tabIndex: nil, isIncognito: false)
    controller.isPageHeld = true
    return controller
  }
}

/// A browser window and its native chrome, all floating over the page.
@MainActor
final class BrowserWindowController: NSObject, FiberWindow {
  private static let defaultWindowSize = NSSize(width: 1280, height: 820)
  private static let minWindowSize = NSSize(width: 480, height: 320)
  /// How far the traffic lights' capsule and the find bar float from the
  /// window's edges.
  fileprivate static let edgeInset: CGFloat = 16
  /// The glass capsule behind the traffic lights extends this far past them,
  /// rim included.
  fileprivate static let windowControlsPadding = NSSize(width: 14, height: 13)
  /// Where the traffic lights go: their capsule's top-left corner sits
  /// `edgeInset` from the window's.
  fileprivate static let windowControlsLayout = WindowFrame.Layout(
    buttonsInset: edgeInset + windowControlsPadding.width,
    // The traffic lights are 14pt, centered in the title bar.
    titlebarHeight: 2 * (edgeInset + windowControlsPadding.height) + 14)
  /// The window's own corner radius, which the page's corners match.
  static let pageCornerRadius: CGFloat = 16

  var window: NSWindow { browserWindow }

  static func controller(for window: NSWindow) -> BrowserWindowController? {
    (window as? BrowserWindow)?.controller
  }

  static var all: [BrowserWindowController] {
    NSApp.windows.compactMap { ($0 as? BrowserWindow)?.controller }
  }
  var omnibox: any FiberOmnibox { omnibar }
  var extensions: any FiberExtensions { extensionsController }
  var downloads: any FiberDownloads { windowDownloads }
  var shelves: any FiberShelves { windowShelves }
  var findBar: any FiberFindBar { madeFindBar ?? makeFindBar() }

  private let browserWindow: BrowserWindow
  var actions: (any FiberWindowActions)? {
    didSet { browserWindow.menuActionTarget = actions }
  }
  var tabIndex: (any FiberTabIndex)?
  /// In the top-right corner, after a tab opens from the active one.
  private let openedTabNotice = OpenedTabNotice()
  /// In the opened-tab notice's place, but over the omnibar, which a New Tab
  /// page opens, and everything else but the veil.
  private let pressAgainNotice = PressAgainNotice()
  /// Toggled with Command-S. Over everything but the window controls bar and
  /// the veil, one at a time with the omnibar and the command palette.
  fileprivate let tabOverlay: TabOverlay
  /// Under the tab overlay, the omnibar and the command palette.
  private let panelDimming = PanelDimming()
  private var isPanelDimmingUpdateScheduled = false
  /// The active tab's page's mean CIE L*, as last measured, for the tab
  /// overlay's dimming over it.
  private var pageLightness: Double?
  /// Nil until first used (see makeOmnibar()).
  private var madeOmnibar: Omnibar?
  private var omnibar: Omnibar { madeOmnibar ?? makeOmnibar() }
  /// Made the first time it opens (see makeCommandPalette()).
  private var commandPalette: CommandPalette?
  /// Made the first time the browser finds in the window (see makeFindBar()).
  private var madeFindBar: FindBar?
  /// The window's tabs, for a command palette made later.
  private var windowTabs: [FiberTabState] = []
  private var activeTabID = 0
  private var pins: [FiberPinState] = []
  /// Whether the window has pins at all, which Incognito's don't.
  private var canPin = false
  private var shelfStates: [FiberShelfState] = []
  private lazy var extensionsController = ExtensionsController(
    bar: tabOverlay.extensionsBar, bubbles: extensionBubbles,
    popupLayer: extensionPopups,
    restoreFocus: { [weak self] in self?.actions?.restoreFocus() },
    isBarShown: { [weak self] in self?.tabOverlay.isOpen ?? false },
    hiddenMenuButtonRect: { [weak self] in
      guard let self, let content = self.window.contentView else {
        return nil
      }
      // In the window's top-right corner, where the find bar's close button
      // goes.
      let size = GlassCapsule.buttonSize
      let inset = Self.edgeInset + (GlassCapsule.height - size) / 2
      return (
        content,
        NSRect(
          x: content.bounds.maxX - inset - size,
          y: content.bounds.maxY - inset - size, width: size, height: size)
      )
    })
  private let windowDownloads = WindowDownloads()
  private let windowShelves = WindowShelves()
  private let newTabView: NewTabView
  private let sadTabView = SadTabView()
  /// Over the page.
  private let extensionBubbles = ExtensionBubbles()
  /// Over the tab overlay and the traffic lights, so over the omnibar,
  /// command palette and what the veil's up for too, which close its popup as
  /// they open.
  private let extensionPopups = ExtensionPopupLayer()
  /// Over the page while the active tab has key passthrough.
  private let keyPassthroughBubble = KeyPassthroughBubble()
  fileprivate private(set) var hasKeyPassthrough = false
  /// Whose browser the user is in: the window's, or an extension window's,
  /// while its page has focus.
  private var activeBrowser = ActiveBrowser.none
  /// The page, and the active tab's DevTools filling the content area under
  /// it; the veil blurs them.
  private let contentArea = NSView()
  /// Holds DevTools' view, rounded like the window.
  private let devToolsArea = NSView()
  private var devTools: FiberDevTools?
  /// Holds `pageView`, where DevTools puts the page; swiping between pages
  /// moves it.
  private let pageArea = NSView()
  /// The page and what the window draws over it (the New Tab page, a sad tab),
  /// with its corners rounded like the window's.
  private let pageView = ResizingView()
  /// Each holds a page: the active tab's, and in a split, the other's beside
  /// it. As the split's other tab becomes active, they trade roles, staying
  /// where they are.
  private var activePane = PagePane()
  private var otherPane = PagePane()
  private let splitDivider = SplitDivider()
  /// Over the split's other page while it's the New Tab page.
  private let otherNewTabView: NewTabView
  private var split: FiberSplit?
  /// The split's left page's share of the page area, as the browser last
  /// said or the divider is being dragged to.
  private var splitRatio = 0.5
  private var isDraggingDivider = false
  /// The window's peeks, and the one whose pages show: its card over its
  /// lower page, which fills the page area behind it (see FiberPeek).
  private var peeks: [FiberPeek] = []
  private var shownPeek: FiberPeek?
  /// The window's tabs as it last heard of its peeks, to tell one that just
  /// opened.
  private var peekKnownTabIDs: Set<Int> = []
  /// Where the shown peek's card is, in the page view.
  private var peekCardFrame: NSRect?
  /// The lower page of a peek that was just expanded, until its card has
  /// grown over it.
  private weak var retiringLowerView: NSView?
  /// The closing peek's card, as what its page showed (see
  /// willClosePeek(withID:snapshot:)).
  private var closingPeekCard: (tabID: Int, view: NSView)?
  /// Over the shown peek's lower page.
  private let peekBackdrop = PeekBackdrop()
  private let peekButtons = PeekButtons()
  /// Whether the active tab is on Fiber's New Tab page, which `newTabView`
  /// draws over the (empty) page.
  private var isNewTabPage = false
  /// A startup window's page, and the omnibar over it, don't show until
  /// showPage(). The New Tab page's mark, which is usually what the page turns
  /// out to be, stands in meanwhile.
  fileprivate var isPageHeld = false {
    didSet {
      pageArea.alphaValue = isPageHeld ? 0 : 1
      madeOmnibar?.view.isHeld = isPageHeld
      updateHeldPagePlaceholder()
    }
  }
  /// Under the page while it's held.
  private var heldPagePlaceholder: NewTabView?
  /// What the window shows of the active page, over it in its pane (see
  /// placeOverPage()).
  private let pageOverlay = PassthroughView()
  private let progressBar = LoadProgressBar()
  private let statusBubble = StatusBubble()
  /// The window's floating controls, over all of the content area that isn't
  /// DevTools, laid out as if it were the window.
  private let controlsView = PassthroughView()
  /// Blurs the page and darkens the window while it waits on the user.
  private lazy var veil = Veil(blurring: contentArea)
  private lazy var historySwipe = HistorySwipe(pageArea: pageArea, page: pageView)
  /// What the window is waiting on the user for, over the veil: the profile
  /// switcher.
  private var veilContent: (any VeilContent)?
  /// What each tab's page asks, by tab ID; the active tab's shows, unless
  /// the window's own does.
  private var tabBubbles: [Int: PromptBubble] = [:]
  /// What the window asks, over whichever tab is active.
  private var windowBubble: PromptBubble?
  private weak var responderBeforeVeilContent: NSResponder?
  private let windowControlsBar = WindowControlsBar()
  /// Set while a page is fullscreen (a video, say), which shows alone.
  private var isPageFullScreen = false
  /// The tab overlay hides while a page is fullscreen, and while DevTools
  /// emulates a device, whose controls take their place.
  private var areControlsVisible: Bool {
    !isPageFullScreen && devTools?.emulatesDevice != true
  }
  private weak var contentsView: NSView?

  init(
    frame: NSRect, actions: (any FiberWindowActions)?,
    tabIndex: (any FiberTabIndex)?, isIncognito: Bool
  ) {
    _ = GlassLuma.ignored
    self.actions = actions
    self.tabIndex = tabIndex
    tabOverlay = TabOverlay(isIncognito: isIncognito)
    newTabView = NewTabView(isIncognito: isIncognito)
    otherNewTabView = NewTabView(isIncognito: isIncognito)
    let styleMask: NSWindow.StyleMask = [
      .titled, .closable, .miniaturizable, .resizable, .fullSizeContentView,
    ]
    // At its final size, so that it's laid out once.
    browserWindow = BrowserWindow(
      contentRect: frame.isEmpty
        ? NSRect(origin: .zero, size: Self.defaultWindowSize)
        : NSWindow.contentRect(forFrameRect: frame, styleMask: styleMask),
      styleMask: styleMask,
      backing: .buffered,
      defer: false)
    super.init()

    let window = browserWindow
    window.isReleasedWhenClosed = false
    window.delegate = self
    window.controller = self
    window.menuActionTarget = actions
    window.minSize = Self.minWindowSize
    window.title = "Fiber"
    // Like Safari's Private Browsing windows. The page keeps the system's
    // appearance.
    if isIncognito {
      window.appearance = NSAppearance(named: .darkAqua)
    }
    // The page fills the window, title bar area included, with the traffic
    // lights over it. The page title is kept for the Window menu and Mission
    // Control.
    window.titleVisibility = .hidden
    window.titlebarAppearsTransparent = true
    // Pages under the title bar get its clicks and don't move the window
    // (patches/chromium/content-app_shim_remote_cocoa-…); only the window
    // controls bar does. BrowserWindow moves the traffic lights (see
    // windowControlsLayout).
    window.collectionBehavior.insert(.fullScreenPrimary)
    // Fiber has its own tabs; keep AppKit from merging windows.
    window.tabbingMode = .disallowed

    let content = window.contentView!
    contentArea.frame = content.bounds
    contentArea.autoresizingMask = [.width, .height]
    contentArea.wantsLayer = true
    content.addSubview(contentArea)

    devToolsArea.frame = contentArea.bounds
    devToolsArea.autoresizingMask = [.width, .height]
    devToolsArea.wantsLayer = true
    devToolsArea.layer?.masksToBounds = true
    devToolsArea.layer?.cornerRadius = Self.pageCornerRadius
    devToolsArea.layer?.cornerCurve = .continuous
    devToolsArea.isHidden = true
    contentArea.addSubview(devToolsArea)

    pageArea.frame = contentArea.bounds
    pageArea.autoresizingMask = [.width, .height]
    pageArea.wantsLayer = true
    // A swipe moves the page within it, clear of DevTools.
    pageArea.layer?.masksToBounds = true
    contentArea.addSubview(pageArea)

    pageView.frame = pageArea.bounds
    pageView.autoresizingMask = [.width, .height]
    pageView.wantsLayer = true
    // Clips the page's own layer too.
    pageView.layer?.masksToBounds = true
    pageView.layer?.cornerRadius = Self.pageCornerRadius
    pageView.layer?.cornerCurve = .continuous
    pageArea.addSubview(pageView)
    updatePageCorners()

    // The active tab's pane fills the page until there's a split (see
    // layoutPanes()).
    for pane in [activePane, otherPane] {
      pane.frame = pageView.bounds
      pane.autoresizingMask = [.width, .height]
      pageView.addSubview(pane)
    }
    otherPane.isHidden = true
    peekBackdrop.frame = pageView.bounds
    peekBackdrop.isHidden = true
    peekBackdrop.onClick = { [weak self] in self?.closeShownPeek() }
    pageView.addSubview(peekBackdrop)
    otherNewTabView.isHidden = true
    otherNewTabView.onClick = { [weak self] in self?.selectOtherSplitTab() }
    pageView.addSubview(otherNewTabView)
    pageView.onResize = { [weak self] in
      if self?.isSplitShown == true || self?.isPeekShown == true {
        self?.layoutPanes()
      }
    }

    // Over the page (see setContentsView(_:)).
    newTabView.frame = pageView.bounds
    newTabView.autoresizingMask = [.width, .height]
    newTabView.isHidden = true
    newTabView.onClick = { [weak self] in self?.showOmnibar() }
    pageView.addSubview(newTabView)
    sadTabView.frame = pageView.bounds
    sadTabView.autoresizingMask = [.width, .height]
    sadTabView.isHidden = true
    sadTabView.onButton = { [weak self] in self?.actions?.pressSadTabButton() }
    sadTabView.onHelp = { [weak self] in self?.actions?.openSadTabHelp() }
    pageView.addSubview(sadTabView)
    splitDivider.isHidden = true
    splitDivider.onDrag = { [weak self] x, isDone in
      self?.dragDivider(to: x, isDone: isDone)
    }
    splitDivider.onReset = { [weak self] in self?.actions?.setSplitRatio(0.5) }
    pageView.addSubview(splitDivider)
    peekButtons.isHidden = true
    peekButtons.onClose = { [weak self] in self?.closeShownPeek() }
    peekButtons.onExpand = { [weak self] in
      if let peek = self?.shownPeek {
        self?.actions?.expandPeek(withTabID: peek.peekTabID)
      }
    }
    pageView.addSubview(peekButtons)

    pageOverlay.frame = activePane.bounds
    pageOverlay.autoresizingMask = [.width, .height]
    activePane.addSubview(pageOverlay)
    progressBar.autoresizingMask = [.width, .minYMargin]
    pageOverlay.addSubview(progressBar)
    statusBubble.frame = pageOverlay.bounds
    statusBubble.autoresizingMask = [.width, .height]
    pageOverlay.addSubview(statusBubble)

    controlsView.frame = content.bounds
    controlsView.autoresizingMask = [.width, .height]
    controlsView.wantsLayer = true
    // What's over the page stays off DevTools.
    controlsView.layer?.masksToBounds = true
    content.addSubview(controlsView)

    extensionBubbles.frame = content.bounds
    extensionBubbles.autoresizingMask = [.width, .height]
    extensionBubbles.onFocusPage = { [weak self] in self?.actions?.focusPage() }
    extensionBubbles.onRemove = { [weak self] in self?.updateActiveBrowser() }
    extensionBubbles.keepClear = { [weak self] in
      self?.extensionBubblesKeepClear() ?? []
    }
    controlsView.addSubview(extensionBubbles)

    keyPassthroughBubble.place(in: controlsView.bounds)
    keyPassthroughBubble.autoresizingMask = [.minXMargin, .minYMargin]
    keyPassthroughBubble.onEnd = { [weak self] in
      self?.actions?.endKeyPassthrough()
    }
    controlsView.addSubview(keyPassthroughBubble)

    placeNotices(animated: false)
    openedTabNotice.autoresizingMask = [.minXMargin, .minYMargin]
    openedTabNotice.onSelect = { [weak self] tabID in
      self?.actions?.selectTab(withID: tabID)
    }
    openedTabNotice.onClose = { [weak self] tabID in
      self?.actions?.closeTab(withID: tabID)
    }
    openedTabNotice.onMenu = { [weak self] tabID, event in
      self?.showMenu(
        forTabWithID: tabID, event: event, in: self?.openedTabNotice)
    }
    controlsView.addSubview(openedTabNotice)

    configureTabOverlay()
    extensionPopups.autoresizingMask = [.width, .height]
    extensionPopups.keepClear = { [weak self] in
      self?.extensionPopupsKeepClear() ?? []
    }
    placeExtensionPopups()
    configureWindowControls()
    updateWindowControls(animated: false)

    pressAgainNotice.autoresizingMask = [.minXMargin, .minYMargin]
    content.addSubview(pressAgainNotice)

    // Over everything; what the window waits on goes over it.
    veil.dimView.frame = content.bounds
    veil.dimView.autoresizingMask = [.width, .height]
    content.addSubview(veil.dimView)

    if frame.isEmpty {
      window.center()
    } else if window.frame != frame {
      window.setFrame(frame, display: false)
    }
    SlowMotion.pace(window)
  }

  /// Over everything but the close-window notice and the veil, one at a time
  /// with the command palette (see makeCommandPalette()). Made on first use,
  /// which for a startup window is once the browser takes it, so the window
  /// shows sooner.
  private func makeOmnibar() -> Omnibar {
    let omnibar = Omnibar()
    let content = window.contentView!
    omnibar.view.frame = content.bounds
    omnibar.view.autoresizingMask = [.width, .height]
    omnibar.view.isHeld = isPageHeld
    content.addSubview(
      omnibar.view, positioned: .below, relativeTo: pressAgainNotice)
    omnibar.onOpen = { [weak self] in
      self?.openedTabNotice.dismiss()
      self?.commandPalette?.close()
      self?.extensionsController.closePopup()
      self?.replaceTabOverlay()
    }
    omnibar.onDismiss = { [weak self] in self?.closeOmnibar() }
    omnibar.canOpenForTab = { [weak self] in
      self?.tabOverlay.isOpen != true && self?.windowBubble == nil
    }
    omnibar.view.onShowOrHide = { [weak self] in
      self?.schedulePanelDimmingUpdate()
    }
    madeOmnibar = omnibar
    return omnibar
  }

  /// Over the page, under extension windows' bubbles, which move out of its
  /// way.
  private func makeFindBar() -> FindBar {
    let findBar = FindBar()
    extensionBubbles.superview?.addSubview(
      findBar, positioned: .below, relativeTo: extensionBubbles)
    findBar.autoresizingMask = [.minXMargin, .minYMargin]
    findBar.onOpen = { [weak self] in
      self?.openedTabNotice.dismiss()
      self?.madeOmnibar?.close()
      self?.commandPalette?.close()
      self?.replaceTabOverlay()
    }
    findBar.onShowOrHide = { [weak self] in
      self?.placeFindBar(animated: true)
    }
    madeFindBar = findBar
    placeFindBar(animated: false)
    return findBar
  }

  /// In the top-right corner.
  private func placeFindBar(animated: Bool) {
    guard let findBar = madeFindBar, let container = findBar.superview else {
      return
    }
    let frame = Self.findBarFrame(in: container.bounds)
    NSAnimationContext.runAnimationGroup { context in
      context.duration = animated ? 0.3 : 0
      context.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
      findBar.animator().frame = frame
    }
    extensionBubbles.keepClearDidChange(animated: animated)
    placeNotices(animated: animated)
  }

  private static func findBarFrame(in bounds: NSRect) -> NSRect {
    let width = min(FindBar.width, bounds.width - 2 * edgeInset)
    return NSRect(
      x: bounds.maxX - edgeInset - width,
      y: bounds.maxY - edgeInset - FindBar.height, width: width,
      height: FindBar.height)
  }

  /// The open find bar and the key passthrough bubble, worked out from the
  /// bounds, which may be resizing.
  private func extensionBubblesKeepClear() -> [NSRect] {
    guard let container = extensionBubbles.superview else {
      return []
    }
    var rects: [NSRect] = []
    if madeFindBar?.isOpen == true {
      rects.append(Self.findBarFrame(in: container.bounds))
    }
    if keyPassthroughBubble.isShown {
      rects.append(KeyPassthroughBubble.capsuleFrame(in: container.bounds))
    }
    return rects.map { extensionBubbles.convert($0, from: container) }
  }

  /// In the frame view, over the title bar, which AppKit keeps over the
  /// content view and puts back on top as the window leaves fullscreen.
  private func placeExtensionPopups() {
    guard let frameView = window.contentView?.superview,
      frameView.subviews.last !== extensionPopups
    else {
      return
    }
    extensionPopups.frame = frameView.bounds
    frameView.addSubview(extensionPopups, positioned: .above, relativeTo: nil)
  }

  private func extensionPopupsKeepClear() -> [NSRect] {
    guard showsWindowControlsBar else {
      return []
    }
    let capsule = windowControlsBar.capsule
    return [extensionPopups.convert(capsule.frame, from: capsule.superview)]
  }

  /// In the controls' top-right corner, below the find bar while it's open.
  private func placeNotices(animated: Bool) {
    var inset = NSSize(width: Self.edgeInset, height: Self.edgeInset)
    if madeFindBar?.isOpen == true {
      inset.height += FindBar.height + GlassCapsule.spacing
    }
    let frame = OpenedTabNotice.frame(in: controlsView.bounds, inset: inset)
    // That one's in the content view, beside the controls.
    let closeWindowFrame = PressAgainNotice.frame(
      in: controlsView.frame, inset: inset)
    NSAnimationContext.runAnimationGroup { context in
      context.duration = animated ? 0.3 : 0
      context.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
      openedTabNotice.animator().frame = frame
      pressAgainNotice.animator().frame = closeWindowFrame
    }
  }

  private func updateHeldPagePlaceholder() {
    guard isPageHeld else {
      heldPagePlaceholder?.removeFromSuperview()
      heldPagePlaceholder = nil
      return
    }
    guard heldPagePlaceholder == nil else {
      return
    }
    // Only startup windows hold their page, and they're never Incognito.
    let placeholder = NewTabView(isIncognito: false)
    placeholder.frame = pageArea.frame
    placeholder.autoresizingMask = [.width, .height]
    contentArea.addSubview(placeholder, positioned: .below, relativeTo: pageArea)
    heldPagePlaceholder = placeholder
  }

  private func configureTabOverlay() {
    let content = window.contentView!
    tabOverlay.frame = content.bounds
    tabOverlay.autoresizingMask = [.width, .height]
    tabOverlay.onSelect = { [weak self] tabID in
      self?.closeTabOverlay(restoringFocus: false)
      self?.actions?.selectTab(withID: tabID)
    }
    tabOverlay.onClose = { [weak self] tabID in
      self?.actions?.closeTab(withID: tabID)
    }
    tabOverlay.onOpenPin = { [weak self] pinID in
      self?.closeTabOverlay(restoringFocus: false)
      self?.actions?.openPin(withID: pinID)
    }
    tabOverlay.onResetPin = { [weak self] pinID in
      self?.actions?.resetPin(withID: pinID)
    }
    tabOverlay.onMovePin = { [weak self] pinID, index in
      self?.actions?.movePin(withID: pinID, to: index)
    }
    tabOverlay.onMoveTab = { [weak self] tabID, beforeTabID in
      self?.actions?.moveTab(withID: tabID, beforeTabWithID: beforeTabID)
    }
    tabOverlay.onSplit = { [weak self] tabID, leftTabID in
      self?.actions?.splitTab(withID: tabID, besideTabWithID: leftTabID)
    }
    tabOverlay.onSplitCopy = { [weak self] pinID, leftTabID in
      self?.actions?.splitCopyOfPin(withID: pinID, besideTabWithID: leftTabID)
    }
    tabOverlay.onEndSplit = { [weak self] in self?.actions?.endSplit() }
    tabOverlay.onSplitMenu = { [weak self] event in
      guard let self, let actions = self.actions, let split = self.split else {
        return
      }
      let pinTabIDs = self.pins.map(\.tabID)
        + self.shelfStates.flatMap(\.pages).map(\.tabID)
      NSMenu.popUpContextMenu(
        TabMenus.menu(
          forSplitWithRightTabID: split.rightTabID,
          canSwap: !pinTabIDs.contains(split.leftTabID), actions: actions),
        with: event, for: self.tabOverlay)
    }
    tabOverlay.onUnpin = { [weak self] pinID in
      self?.actions?.unpinPin(withID: pinID)
    }
    tabOverlay.onPinMenu = { [weak self] pin, event in
      self?.showMenu(for: pin, event: event)
    }
    tabOverlay.onTabMenu = { [weak self] tabID, event in
      self?.showMenu(forTabWithID: tabID, event: event, in: self?.tabOverlay)
    }
    tabOverlay.onAddressClick = { [weak self] in self?.showOmnibar() }
    tabOverlay.onDownloadAction = { [weak self] action in
      if action.leavesOverlay {
        self?.closeTabOverlay()
      }
      self?.windowDownloads.perform(action)
    }
    tabOverlay.onDownloadsShown = { [weak self] in
      self?.windowDownloads.didShow()
    }
    windowDownloads.onChange = { [weak self] downloads in
      self?.tabOverlay.setDownloads(downloads)
    }
    configureShelves()
    tabOverlay.onDismiss = { [weak self] in self?.closeTabOverlay() }
    tabOverlay.onShowOrHide = { [weak self] in
      self?.schedulePanelDimmingUpdate()
      self?.updateWindowControls(animated: true)
    }
    panelDimming.frame = content.bounds
    panelDimming.autoresizingMask = [.width, .height]
    content.addSubview(panelDimming)
    content.addSubview(tabOverlay)
  }

  private func configureShelves() {
    let shelves = windowShelves
    windowShelves.onChange = { [weak self] states in
      self?.shelfStates = states
      self?.tabOverlay.setShelves(states)
    }
    tabOverlay.onOpenShelfPage = { [weak self] pageID in
      self?.closeTabOverlay(restoringFocus: false)
      shelves.actions?.openShelfPage(withID: pageID)
    }
    tabOverlay.onRemoveShelfPage = { pageID in
      shelves.actions?.removeShelfPage(withID: pageID)
    }
    tabOverlay.onMoveTabToShelf = { tabID, shelfID in
      shelves.actions?.moveTab(withID: tabID, toShelfWithID: shelfID)
    }
    tabOverlay.onMoveShelfPage = { pageID, shelfID in
      shelves.actions?.moveShelfPage(withID: pageID, toShelfWithID: shelfID)
    }
    tabOverlay.onAddShelf = { shelves.actions?.addShelfNamed("Untitled") }
    tabOverlay.onRenameShelf = { shelfID, name in
      shelves.actions?.renameShelf(withID: shelfID, to: name)
    }
    tabOverlay.onRemoveShelf = { shelfID in
      shelves.actions?.removeShelf(withID: shelfID)
    }
    tabOverlay.onShelfMenu = { [weak self] shelf, event in
      guard let self else {
        return
      }
      let overlay = self.tabOverlay
      let menu = TabMenus.menu(
        for: shelf,
        rename: { [weak overlay] in overlay?.beginRename(shelf.shelfID) },
        delete: { [weak overlay] in overlay?.deleteShelf(shelf.shelfID) })
      NSMenu.popUpContextMenu(menu, with: event, for: overlay)
    }
    tabOverlay.onShelfPageMenu = { [weak self] page, shelf, event in
      self?.showMenu(for: page, on: shelf, event: event, in: self?.tabOverlay)
    }
  }

  /// A shelf page's, in the tab overlay, or for its tab.
  private func showMenu(
    for page: FiberPinState, on shelf: FiberShelfState, event: NSEvent,
    in view: NSView?
  ) {
    guard let actions, let shelvesActions = windowShelves.actions, let view
    else {
      return
    }
    NSMenu.popUpContextMenu(
      TabMenus.menu(
        for: page, on: shelf, shelves: shelfStates,
        splitLeftTabID: splitLeftTab(beside: nil), actions: actions,
        shelvesActions: shelvesActions),
      with: event, for: view)
  }

  /// Once what's opening in place of what closed has opened, so switching
  /// between them keeps the dimming.
  private func schedulePanelDimmingUpdate() {
    guard !isPanelDimmingUpdateScheduled else {
      return
    }
    isPanelDimmingUpdateScheduled = true
    DispatchQueue.main.async { [weak self] in
      MainActor.assumeIsolated {
        guard let self else {
          return
        }
        self.isPanelDimmingUpdateScheduled = false
        self.panelDimming.setShown(
          self.tabOverlay.isOpen || self.madeOmnibar?.view.isShown == true
            || self.commandPalette?.view.isShown == true)
      }
    }
  }

  /// Not while the veil's up, or the controls are hidden.
  fileprivate var canShowTabOverlay: Bool {
    actions != nil && veilContent == nil && areControlsVisible
  }

  fileprivate func toggleTabOverlay() {
    if tabOverlay.isOpen {
      closeTabOverlay()
    } else if canShowTabOverlay {
      openedTabNotice.dismiss()
      madeOmnibar?.close()
      commandPalette?.close()
      measurePageLightness()
      tabOverlay.open()
    }
  }

  /// Darkens the tab overlay's dimming for how light the page looks: at once
  /// as it last did, or as the window's background, which shows until the
  /// page draws (and the New Tab page matches), then as it does now.
  private func measurePageLightness() {
    tabOverlay.setPageLightness(pageLightness ?? windowBackgroundLightness)
    let contentsView = contentsView
    actions?.capturePageThumbnail { [weak self] thumbnail in
      MainActor.assumeIsolated {
        guard let self, self.contentsView === contentsView, let thumbnail,
          let lightness = Dimming.lightness(of: thumbnail)
        else {
          return
        }
        self.pageLightness = lightness
        self.tabOverlay.setPageLightness(lightness)
      }
    }
  }

  private var windowBackgroundLightness: Double {
    var lightness: Double?
    window.effectiveAppearance.performAsCurrentDrawingAppearance {
      lightness = Dimming.lightness(of: window.backgroundColor)
    }
    return lightness ?? 100
  }

  /// Gives the active tab the keyboard back, unless a tab switched to or
  /// what's opening in the overlay's place takes it. A New Tab page that
  /// became active under the overlay opens the omnibar only now.
  private func closeTabOverlay(restoringFocus: Bool = true) {
    guard tabOverlay.isOpen else {
      return
    }
    tabOverlay.close()
    extensionsController.closeMenu()
    if restoringFocus {
      actions?.restoreFocus()
    }
  }

  /// While open, the tab overlay keeps the keyboard from the rest of the
  /// window, which Chrome gives a page it switches to (as when the active tab
  /// closes), though not from an extension's popup opened from it.
  fileprivate func tabOverlayKeepsKeyboard(from responder: NSResponder?)
    -> Bool
  {
    guard tabOverlay.isOpen else {
      return false
    }
    guard let view = responder as? NSView else {
      return true
    }
    return !view.isDescendant(of: tabOverlay)
      && !view.isDescendant(of: extensionPopups)
  }

  /// For what opens in its place, which it gets out of the way of at once,
  /// even partway through closing.
  private func replaceTabOverlay() {
    if tabOverlay.isOpen {
      extensionsController.closeMenu()
    }
    tabOverlay.close(forReplacement: true)
  }

  private var windowControlButtons: [NSButton] {
    [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton]
      .compactMap { window.standardWindowButton($0) }
  }

  /// Puts the window controls bar around the traffic lights, over the tab
  /// overlay, whose dimming shows through it.
  private func configureWindowControls() {
    // Where AppKit put the traffic lights, in the content view's coordinates.
    window.layoutIfNeeded()
    let buttonsFrame = windowControlButtons.reduce(NSRect.null) {
      $0.union($1.convert($1.bounds, to: nil))
    }
    guard !buttonsFrame.isNull else {
      return
    }
    let content = window.contentView!
    windowControlsBar.place(
      in: content.bounds, aroundButtons: buttonsFrame,
      padding: Self.windowControlsPadding)
    windowControlsBar.autoresizingMask = [.width, .minYMargin]
    windowControlsBar.underlyingView = tabOverlay
    content.addSubview(windowControlsBar)
  }

  /// The traffic lights and their bar show with the tab overlay. While the
  /// window is fullscreen, AppKit shows the traffic lights with the menu bar,
  /// without the bar.
  private func updateWindowControls(animated: Bool) {
    let showsButtons =
      tabOverlay.isOpen || window.styleMask.contains(.fullScreen)
    let showsBar = showsWindowControlsBar
    windowControlsBar.isShown = showsBar
    // Faded out, they'd still take clicks meant for the page; they're hidden
    // once the fade ends.
    let views = windowControlButtons + [windowControlsBar]
    for view in views where view.alphaValue == 0 {
      view.isHidden = false
    }
    NSAnimationContext.runAnimationGroup { context in
      context.duration = animated ? (showsButtons ? 0.15 : 0.3) : 0
      for button in windowControlButtons {
        button.animator().alphaValue = showsButtons ? 1 : 0
      }
      windowControlsBar.animator().alphaValue = showsBar ? 1 : 0
    } completionHandler: {
      MainActor.assumeIsolated {
        for view in views {
          view.isHidden = view.alphaValue == 0
        }
      }
    }
  }

  private var showsWindowControlsBar: Bool {
    tabOverlay.isOpen && !window.styleMask.contains(.fullScreen)
  }

  // MARK: FiberWindow

  func setContentsView(_ view: NSView?) {
    if view === contentsView {
      return
    }
    // They were for the tab being switched away from. (The browser opens the
    // omnibar again on a New Tab page.)
    madeOmnibar?.close()
    commandPalette?.close()
    historySwipe.reset()
    pageLightness = nil
    if let view, view === otherPane.contents {
      // The split's other tab, which the browser makes active as the user
      // clicks into its page. Moved, the page would hide and show again.
      (activePane, otherPane) = (otherPane, activePane)
      placeOverPage()
    } else {
      activePane.setContents(view)
    }
    contentsView = view
    if view != nil, tabOverlay.isOpen {
      measurePageLightness()
    }
  }

  func setDevTools(_ devTools: FiberDevTools?) {
    let previous = self.devTools
    self.devTools = devTools
    if devTools?.view !== previous?.view {
      let hadFocus =
        previous.map { isFirstResponder(in: $0.view) } ?? false
      previous?.view.removeFromSuperview()
      if let view = devTools?.view {
        view.frame = devToolsArea.bounds
        view.autoresizingMask = [.width, .height]
        devToolsArea.addSubview(view)
      }
      // AppKit leaves the window itself focused.
      if hadFocus {
        actions?.focusPage()
      }
    }
    devToolsArea.isHidden = devTools == nil
    layoutPage()
    updateMinSize()
    if devTools?.emulatesDevice != previous?.emulatesDevice {
      updateControls()
    }
  }

  func setPageState(_ state: FiberPageState) {
    window.title = state.title.isEmpty ? "Fiber" : state.title
    isNewTabPage = state.isNewTabPage
    if !isNewTabPage {
      pressAgainNotice.dismiss(.closeWindow)
    }
    newTabView.isHidden = !isNewTabPage || state.sadTab != nil
    if let sadTab = state.sadTab {
      sadTabView.show(sadTab)
    }
    sadTabView.isHidden = state.sadTab == nil
    tabOverlay.setAddress(state.displayURL)
    if state.hasKeyPassthrough != hasKeyPassthrough {
      hasKeyPassthrough = state.hasKeyPassthrough
      updateKeyPassthroughBubble()
    }
  }

  func showPage() {
    isPageHeld = false
  }

  func setTabs(_ tabs: [FiberTabState], activeTabID: Int) {
    updateOverlayTabs(tabs, activeTabID: activeTabID)
    openedTabNotice.setTabs(tabs, activeTabID: activeTabID)
    // A tab opened in front (Command-T, a link from another app) is where the
    // user's going; tabs already open can become active under the overlay.
    if !windowTabs.isEmpty,
      !windowTabs.contains(where: { $0.tabID == activeTabID })
    {
      closeTabOverlay()
    }
    windowTabs = tabs
    let didSwitchTabs = activeTabID != self.activeTabID
    self.activeTabID = activeTabID
    if didSwitchTabs {
      pressAgainNotice.dismiss()
    } else if tabs.count != 1 {
      pressAgainNotice.dismiss(.closeWindow)
    }
    commandPalette?.setWindowTabs(tabs, activeTabID: activeTabID)
    removeClosedTabsBubbles()
    updatePromptBubbles(didSwitchTabs: didSwitchTabs)
  }

  /// Comes with every change to the window's tabs, so it lays out again only
  /// for a change to the split.
  func setSplit(_ split: FiberSplit?) {
    let previous = self.split
    self.split = split
    let pair = split.map {
      SplitPair(leftTabID: $0.leftTabID, rightTabID: $0.rightTabID)
    }
    let previousPair = previous.map {
      SplitPair(leftTabID: $0.leftTabID, rightTabID: $0.rightTabID)
    }
    if pair != previousPair {
      tabOverlay.setSplit(pair)
    }
    // Without one, the other pane is a peek's (see setPeeks(_:)).
    if split == nil && previous == nil {
      return
    }
    let other = split?.otherView.flatMap { $0 === contentsView ? nil : $0 }
    guard
      other !== otherPane.contents || pair != previousPair
        || split?.ratio != previous?.ratio
        || split?.otherIsNewTabPage != previous?.otherIsNewTabPage
    else {
      return
    }
    if let split, !isDraggingDivider {
      splitRatio = split.ratio
    }
    if (other == nil) != (otherPane.contents == nil) {
      historySwipe.reset()
    }
    otherPane.setContents(other)
    layoutPanes()
  }

  /// Comes with every change to the window's tabs, so it lays out again only
  /// for a change to the peek that shows.
  func setPeeks(_ peeks: [FiberPeek]) {
    let pairs = { (peeks: [FiberPeek]) in
      peeks.map { [$0.lowerTabID, $0.peekTabID] }
    }
    let didPair = pairs(peeks) != pairs(self.peeks)
    self.peeks = peeks
    // setTabs(_:activeTabID:) had them already, unless they've changed.
    if didPair {
      updateOverlayTabs(windowTabs, activeTabID: activeTabID)
    }
    let knownTabIDs = peekKnownTabIDs
    peekKnownTabIDs = Set(windowTabs.map(\.tabID))
    // A split, which the browser makes expanding its peeks, has the other
    // pane.
    guard split == nil else {
      if shownPeek != nil {
        shownPeek = nil
        showPeekEffects(animated: false)
        pressAgainNotice.dismiss(.closePeek)
      }
      return
    }
    let previous = shownPeek
    let previousCardFrame = peekCardFrame
    let shown = peeks.first { peek in
      guard let contentsView, peek.lowerView != nil, peek.peekView != nil
      else {
        return false
      }
      return peek.lowerView === contentsView || peek.peekView === contentsView
    }
    shownPeek = shown
    if shown?.peekTabID != previous?.peekTabID {
      pressAgainNotice.dismiss(.closePeek)
    }
    let other = shown.flatMap {
      $0.lowerView === contentsView ? $0.peekView : $0.lowerView
    }
    guard
      other !== otherPane.contents || shown?.peekTabID != previous?.peekTabID
        || shown?.lowerTabID != previous?.lowerTabID
    else {
      return
    }
    let isExpanded =
      previous != nil && shown == nil && contentsView != nil
      && contentsView === previous?.peekView
    if isExpanded, let lower = previous?.lowerView,
      otherPane.contents === lower
    {
      retiringLowerView = lower
    } else {
      otherPane.setContents(other)
    }
    if (shown == nil) != (previous == nil) {
      historySwipe.reset()
    }
    layoutPanes()
    if let shown, previous == nil, !knownTabIDs.isEmpty,
      !knownTabIDs.contains(shown.peekTabID)
    {
      animatePeekOpening()
    } else if let previous, shown == nil,
      !windowTabs.contains(where: { $0.tabID == previous.peekTabID })
    {
      animatePeekClosing(previous, cardFrame: previousCardFrame)
    } else if isExpanded {
      animatePeekExpanding(from: previousCardFrame)
    } else {
      showPeekEffects(animated: false)
    }
  }

  /// Over the card at once, since the page can go blank as it unloads, before
  /// its tab closes. One that doesn't close, as its page asks the user to stay,
  /// shows again.
  func willClosePeek(withID tabID: Int, snapshot: NSImage?) {
    closingPeekCard?.view.removeFromSuperview()
    closingPeekCard = nil
    guard let snapshot, shownPeek?.peekTabID == tabID,
      let cardFrame = peekCardFrame
    else {
      return
    }
    let card = makePeekSnapshot(snapshot, frame: cardFrame)
    closingPeekCard = (tabID, card)
    DispatchQueue.main.asyncAfter(
      deadline: .now() + Self.closingPeekTimeout
    ) { [weak self] in
      MainActor.assumeIsolated {
        guard let self, self.closingPeekCard?.view === card else {
          return
        }
        self.closingPeekCard = nil
        card.removeFromSuperview()
      }
    }
  }

  /// The tab overlay shows a peek as the tab it's over: no row of its own,
  /// its favicon tucked into that tab's icon, and that tab active while it
  /// shows.
  private func updateOverlayTabs(_ tabs: [FiberTabState], activeTabID: Int) {
    var peekTabs: [Int: FiberTabState] = [:]
    var lowerTabIDs: [Int: Int] = [:]
    for peek in peeks {
      lowerTabIDs[peek.peekTabID] = peek.lowerTabID
      peekTabs[peek.lowerTabID] = tabs.first { $0.tabID == peek.peekTabID }
    }
    tabOverlay.setPeeks(peekTabs)
    tabOverlay.setTabs(
      tabs.filter { lowerTabIDs[$0.tabID] == nil },
      activeTabID: lowerTabIDs[activeTabID] ?? activeTabID)
  }

  /// Not while the veil's up, or the omnibar, command palette or tab overlay
  /// covers the page.
  func didOpenTab(withID tabID: Int, fromTabWithID openerTabID: Int) {
    guard veilContent == nil, areControlsVisible, madeOmnibar?.isOpen != true,
      commandPalette?.isOpen != true, !tabOverlay.isOpen
    else {
      return
    }
    openedTabNotice.show(tabID: tabID, openedFrom: openerTabID)
  }

  func confirmClose() -> Bool {
    // A held key's repeats don't count, so holding Command-W to close tabs
    // stops at the notice.
    let event = NSApp.currentEvent
    let isRepeat = event?.type == .keyDown && event?.isARepeat == true
    if pressAgainNotice.isShown(for: .closeWindow) && !isRepeat {
      return true
    }
    openedTabNotice.dismiss()
    pressAgainNotice.show(.closeWindow)
    return false
  }

  func confirmClosePeek() -> Bool {
    let event = NSApp.currentEvent
    let isRepeat = event?.type == .keyDown && event?.isARepeat == true
    return pressAgainNotice.isShown(for: .closePeek) && !isRepeat
  }

  func peekDidUseEscape() {
    openedTabNotice.dismiss()
    pressAgainNotice.show(.closePeek)
  }

  func setPins(_ pins: [FiberPinState]) {
    self.pins = pins
    canPin = true
    tabOverlay.setPins(pins)
  }

  private func showMenu(for pin: FiberPinState, event: NSEvent) {
    guard let actions else {
      return
    }
    NSMenu.popUpContextMenu(
      TabMenus.menu(
        for: pin, splitLeftTabID: splitLeftTab(beside: nil),
        actions: actions),
      with: event, for: tabOverlay)
  }

  /// A pin's tab has its pin's menu, and a shelf page's its page's.
  private func showMenu(
    forTabWithID tabID: Int, event: NSEvent, in view: NSView?
  ) {
    guard let actions, let view else {
      return
    }
    for shelf in shelfStates {
      if let page = shelf.pages.first(where: { $0.tabID == tabID }) {
        showMenu(for: page, on: shelf, event: event, in: view)
        return
      }
    }
    let menu =
      pins.first { $0.tabID == tabID }.map {
        TabMenus.menu(
          for: $0, splitLeftTabID: splitLeftTab(beside: nil),
          actions: actions)
      }
      ?? TabMenus.menu(
        forTabWithID: tabID, canPin: canPin, shelves: shelfStates,
        splitLeftTabID: splitLeftTab(beside: tabID), actions: actions,
        shelvesActions: windowShelves.actions)
    NSMenu.popUpContextMenu(menu, with: event, for: view)
  }

  /// The tab `tabID` would go on the right of, or a pin's or shelf page's
  /// copy for nil, unless it's there already.
  private func splitLeftTab(beside tabID: Int?) -> Int? {
    guard split?.rightTabID != tabID else {
      return nil
    }
    return SplitPair.leftTab(
      beside: tabID,
      in: split.map {
        SplitPair(leftTabID: $0.leftTabID, rightTabID: $0.rightTabID)
      },
      tabs: windowTabs, activeTabID: activeTabID)
  }

  func setLoading(_ loading: Bool, progress: Double) {
    if loading {
      progressBar.setProgress(progress)
    } else {
      progressBar.finish()
    }
  }

  func setStatusText(_ text: String) {
    statusBubble.setText(text)
  }

  func hideStatusText() {
    statusBubble.hide()
  }

  func pointerMovedOverPage() {
    let point = statusBubble.convert(
      window.mouseLocationOutsideOfEventStream, from: nil)
    statusBubble.setPointer(statusBubble.bounds.contains(point) ? point : nil)
  }

  func setControlsVisible(_ visible: Bool) {
    isPageFullScreen = !visible
    if isPageFullScreen {
      closeOmnibar()
      closeCommandPalette()
    }
    updateControls()
    layoutPanes()
    showPeekEffects(animated: false)
  }

  private func updateControls() {
    let isVisible = areControlsVisible
    if !isVisible {
      openedTabNotice.dismiss()
      replaceTabOverlay()
    }
    extensionBubbles.isHidden = !isVisible
    updateKeyPassthroughBubble()
    updatePageCorners()
  }

  /// Not while the controls are hidden.
  private func updateKeyPassthroughBubble() {
    let shows = hasKeyPassthrough && areControlsVisible
    guard shows != keyPassthroughBubble.isShown else {
      return
    }
    keyPassthroughBubble.setShown(shows)
    extensionBubbles.keepClearDidChange(animated: true)
  }

  fileprivate func toggleKeyPassthrough() {
    if hasKeyPassthrough {
      actions?.endKeyPassthrough()
    } else {
      actions?.run(.keyPassthrough)
    }
  }

  /// Holding Escape ends the active tab's key passthrough. The page gets the
  /// key too.
  fileprivate func escapeKeyDidChange(_ event: NSEvent) {
    if event.type == .keyUp {
      keyPassthroughBubble.releaseEscape()
    } else if !event.isARepeat,
      event.modifierFlags.isDisjoint(
        with: [.command, .option, .control, .shift])
    {
      keyPassthroughBubble.holdEscape()
    }
  }

  /// Rounds the page and DevTools like the window. A fullscreen page, an
  /// emulated device's screen and a fullscreen window's stay square.
  private func updatePageCorners(windowFullScreen: Bool? = nil) {
    let isWindowFullScreen =
      windowFullScreen ?? window.styleMask.contains(.fullScreen)
    let corners: CACornerMask = [
      .layerMinXMinYCorner, .layerMinXMaxYCorner, .layerMaxXMinYCorner,
      .layerMaxXMaxYCorner,
    ]
    pageView.layer?.maskedCorners =
      !areControlsVisible || isWindowFullScreen ? [] : corners
    devToolsArea.layer?.maskedCorners = isWindowFullScreen ? [] : corners
    placeProgressBar()
  }

  /// Between the rounded top corners of the page it's over: the page area's,
  /// a split's side or a peek's card.
  private func placeProgressBar() {
    let isRounded =
      isSplitShown || isPeekShown
      || !(pageView.layer?.maskedCorners.isEmpty ?? true)
    let inset = isRounded ? Self.pageCornerRadius : 0
    let bounds = pageOverlay.bounds
    progressBar.frame = NSRect(
      x: inset, y: bounds.maxY - LoadProgressBar.height,
      width: max(bounds.width - 2 * inset, 0), height: LoadProgressBar.height)
  }

  // MARK: DevTools

  /// DevTools' own smallest size beside the page (InspectorView.ts), and its
  /// splitter.
  private static let minDevToolsSize = NSSize(width: 251, height: 73)

  /// Puts the page where DevTools says, and the controls over it, unless it's
  /// an emulated device's screen.
  private func layoutPage() {
    let bounds = contentArea.bounds
    var frame = bounds
    if let pageFrame = devTools?.pageFrame, !pageFrame.isEmpty {
      frame = NSRect(
        x: pageFrame.minX, y: bounds.maxY - pageFrame.maxY,
        width: pageFrame.width, height: pageFrame.height)
    }
    // As the window resizes, until DevTools says otherwise, it keeps its size,
    // and an emulated screen keeps its own.
    pageArea.frame = frame
    pageArea.autoresizingMask =
      devTools?.emulatesDevice == true
      ? [.maxXMargin, .minYMargin] : [.width, .height]
    placeOverPage()
  }

  // MARK: Split

  /// Whether the split's other page shows beside the active one, which it
  /// doesn't while a page is fullscreen. Without a split, the other pane holds
  /// a peek's page.
  private var isSplitShown: Bool {
    split != nil && otherPane.contents != nil && !isPageFullScreen
  }

  /// The active tab's page fills the page area, or shares it with the split's
  /// other page, the divider between them, or is a peek's card over its lower
  /// page (or that page, under the card, as one takes the other's place).
  private func layoutPanes() {
    let isShown = isSplitShown
    let peekPanes = shownPeekPanes
    let bounds = pageView.bounds
    var activeFrame = bounds
    var otherFrame = bounds
    if isShown, let split {
      let (left, right) = SplitLayout.frames(in: bounds, ratio: splitRatio)
      let isActiveLeft = activeTabID != split.rightTabID
      activeFrame = isActiveLeft ? left : right
      otherFrame = isActiveLeft ? right : left
      splitDivider.frame = NSRect(
        x: left.maxX, y: bounds.minY, width: right.minX - left.maxX,
        height: bounds.height)
    }
    peekCardFrame = nil
    if let peekPanes {
      let cardFrame = PeekLayout.cardFrame(in: bounds)
      peekCardFrame = cardFrame
      activeFrame = peekPanes.card === activePane ? cardFrame : bounds
      otherFrame = peekPanes.card === activePane ? bounds : cardFrame
      peekButtons.frame = PeekLayout.buttonsFrame(
        beside: cardFrame, in: bounds)
      orderPageViews(lower: peekPanes.lower)
    }
    // An expanded peek's lower page, under the card growing over it.
    let isRetiring =
      retiringLowerView != nil && otherPane.contents === retiringLowerView
    if isRetiring {
      orderPageViews(lower: otherPane)
    }
    peekBackdrop.frame = bounds
    otherPane.frame = otherFrame
    otherPane.isHidden = !isShown && peekPanes == nil && !isRetiring
    otherNewTabView.isHidden = !isShown || split?.otherIsNewTabPage != true
    splitDivider.isHidden = !isShown
    // Laid out afresh as the page area resizes (see pageView.onResize).
    let resizing: NSView.AutoresizingMask =
      isShown || peekPanes != nil ? [] : [.width, .height]
    for view in [activePane, newTabView, sadTabView] {
      view.frame = activeFrame
      view.autoresizingMask = resizing
    }
    activePane.isRounded = isShown || peekPanes?.card === activePane
    otherPane.isRounded = isShown || peekPanes?.card === otherPane
    placeOverPage()
  }

  /// The load progress, the status and the window's controls go over the
  /// active page: all of the page area, or its side of a split.
  private func placeOverPage() {
    let emulatesDevice = devTools?.emulatesDevice == true
    var frame = pageArea.frame
    var resizing: NSView.AutoresizingMask =
      emulatesDevice ? [.maxXMargin, .minYMargin] : [.width, .height]
    if isSplitShown {
      frame = activePane.frame.offsetBy(dx: frame.minX, dy: frame.minY)
      resizing = []
    } else if isPeekShown, let card = peekCardFrame {
      frame = card.offsetBy(dx: frame.minX, dy: frame.minY)
      resizing = []
    }
    // With their panes after a switch (see setContentsView(_:)).
    newTabView.frame = activePane.frame
    sadTabView.frame = activePane.frame
    otherNewTabView.frame = otherPane.frame
    // Part of the page, so it moves and blurs with it: a peek's card as it
    // grows, a page swiped between.
    if pageOverlay.superview !== activePane {
      activePane.addSubview(pageOverlay)
    }
    pageOverlay.frame = activePane.bounds
    pageOverlay.autoresizingMask = [.width, .height]
    placeProgressBar()
    if !emulatesDevice {
      controlsView.frame = frame
      controlsView.autoresizingMask = resizing.isEmpty ? [] : [.width, .height]
      placeNotices(animated: false)
    }
  }

  private func dragDivider(to x: CGFloat, isDone: Bool) {
    isDraggingDivider = !isDone
    splitRatio = SplitLayout.ratio(forGapAt: x, in: pageView.bounds)
    layoutPanes()
    if isDone {
      actions?.setSplitRatio(splitRatio)
    }
  }

  /// The split's tab that isn't active, as clicking its page would.
  private func selectOtherSplitTab() {
    guard let split else {
      return
    }
    actions?.selectTab(
      withID: activeTabID == split.leftTabID
        ? split.rightTabID : split.leftTabID)
  }

  /// Makes room for docked DevTools beside a page as big as the smallest
  /// window, which DevTools keeps it (DeviceModeView.ts), growing the window
  /// if it's smaller.
  private func updateMinSize() {
    var size = Self.minWindowSize
    switch devTools?.dock {
    case .bottom?:
      size.height += Self.minDevToolsSize.height
    case .right?:
      size.width += Self.minDevToolsSize.width
    default:
      break
    }
    guard size != window.minSize else {
      return
    }
    window.minSize = size
    var frame = window.frame
    guard !window.styleMask.contains(.fullScreen),
      frame.width < size.width || frame.height < size.height
    else {
      return
    }
    // Keeping its top-left corner where it is.
    let height = max(frame.height, size.height)
    frame.origin.y = frame.maxY - height
    frame.size = NSSize(width: max(frame.width, size.width), height: height)
    window.setFrame(frame, display: true)
  }

  // MARK: Peek

  private static let peekDuration: TimeInterval = 0.3

  /// Whether the shown peek's card is over its lower page, which it isn't
  /// while a page is fullscreen.
  private var isPeekShown: Bool { shownPeekPanes != nil }

  /// The panes holding the shown peek's pages.
  private var shownPeekPanes: (card: PagePane, lower: PagePane)? {
    guard let peek = shownPeek, !isPageFullScreen else {
      return nil
    }
    if activePane.contents === peek.peekView,
      otherPane.contents === peek.lowerView
    {
      return (activePane, otherPane)
    }
    if otherPane.contents === peek.peekView,
      activePane.contents === peek.lowerView
    {
      return (otherPane, activePane)
    }
    return nil
  }

  /// A peek's card over the backdrop, over its lower page, without moving
  /// either page out of the window, which would hide and show it again.
  private func orderPageViews(lower: PagePane) {
    let card = lower === activePane ? otherPane : activePane
    let order: [NSView] = [
      lower, peekBackdrop, card, otherNewTabView, newTabView, sadTabView,
      splitDivider, peekButtons,
    ]
    guard pageView.subviews.filter({ view in order.contains(view) }) != order
    else {
      return
    }
    var ranks: [ObjectIdentifier: Int] = [:]
    for (rank, view) in order.enumerated() {
      ranks[ObjectIdentifier(view)] = rank
    }
    withUnsafeMutablePointer(to: &ranks) { pointer in
      pageView.sortSubviews(
        { a, b, context in
          let ranks = context!.assumingMemoryBound(
            to: [ObjectIdentifier: Int].self
          ).pointee
          let rankA = ranks[ObjectIdentifier(a)] ?? .max
          let rankB = ranks[ObjectIdentifier(b)] ?? .max
          return rankA < rankB
            ? .orderedAscending
            : rankA > rankB ? .orderedDescending : .orderedSame
        }, context: pointer)
    }
  }

  /// Blurs and darkens the shown peek's lower page and shows the card's
  /// buttons, or takes them away.
  private func showPeekEffects(animated: Bool) {
    let panes = shownPeekPanes
    let duration = animated ? Self.peekDuration : 0
    for pane in [activePane, otherPane]
    where retiringLowerView == nil || pane.contents !== retiringLowerView {
      pane.blur.setRadius(
        pane === panes?.lower ? PeekLayout.blurRadius : 0, duration: duration)
    }
    setPeekBackdropShown(panes != nil, duration: duration)
    peekButtons.isHidden = false
    peekButtons.setShown(panes != nil, animated: animated)
  }

  private func setPeekBackdropShown(_ shown: Bool, duration: TimeInterval) {
    peekBackdrop.takesClicks = shown
    if shown {
      peekBackdrop.isHidden = false
    }
    peekBackdrop.setOpacity(
      shown ? PeekLayout.dimOpacity : 0, duration: duration)
    guard !shown else {
      return
    }
    DispatchQueue.main.asyncAfter(
      deadline: .now() + SlowMotion.duration(duration)
    ) { [weak self] in
      MainActor.assumeIsolated {
        if self?.peekBackdrop.takesClicks == false {
          self?.peekBackdrop.isHidden = true
        }
      }
    }
  }

  /// The card grows from the pointer as the page behind blurs.
  private func animatePeekOpening() {
    showPeekEffects(animated: true)
    guard let card = shownPeekPanes?.card, let layer = card.layer else {
      return
    }
    let frame = card.frame
    var point = pageView.convert(
      window.mouseLocationOutsideOfEventStream, from: nil)
    if !pageView.bounds.contains(point) {
      point = NSPoint(x: frame.midX, y: frame.midY)
    }
    let size = NSSize(
      width: max(frame.width * 0.1, 24), height: max(frame.height * 0.1, 24))
    let start = NSRect(
      x: point.x - size.width / 2, y: point.y - size.height / 2,
      width: size.width, height: size.height)
    // The downloads list's spring, quicker for so much larger a piece.
    let grow = CASpringAnimation(perceptualDuration: 0.34, bounce: 0.22)
    grow.duration = grow.settlingDuration
    let fade = CABasicAnimation(keyPath: "opacity")
    fade.fromValue = 0
    fade.toValue = 1
    fade.duration = 0.12
    grow.keyPath = "transform"
    grow.fromValue = PeekLayout.transform(
      from: frame, to: start, anchor: layer.anchorPoint)
    grow.toValue = CATransform3DIdentity
    layer.add(grow, forKey: "peek")
    layer.add(fade, forKey: "peekFade")
  }

  /// The card grows to fill the page area as the page behind it goes.
  private func animatePeekExpanding(from cardFrame: NSRect?) {
    setPeekBackdropShown(false, duration: Self.peekDuration)
    peekButtons.setShown(false, animated: true)
    for pane in [activePane, otherPane]
    where retiringLowerView == nil || pane.contents !== retiringLowerView {
      pane.blur.setRadius(0, duration: 0)
    }
    if let cardFrame, let layer = activePane.layer {
      let grow = CASpringAnimation(perceptualDuration: 0.4, bounce: 0)
      grow.keyPath = "transform"
      grow.fromValue = PeekLayout.transform(
        from: activePane.frame, to: cardFrame, anchor: layer.anchorPoint)
      grow.toValue = CATransform3DIdentity
      grow.duration = grow.settlingDuration
      layer.add(grow, forKey: "peek")
      let corners = CABasicAnimation(keyPath: "cornerRadius")
      corners.fromValue = Self.pageCornerRadius
      corners.toValue = layer.cornerRadius
      corners.duration = grow.duration
      layer.add(corners, forKey: "peekCorners")
    }
    let retiring = retiringLowerView
    DispatchQueue.main.asyncAfter(
      deadline: .now() + SlowMotion.duration(Self.peekDuration)
    ) { [weak self] in
      MainActor.assumeIsolated {
        guard let self, let retiring, self.retiringLowerView === retiring
        else {
          return
        }
        self.retiringLowerView = nil
        guard self.otherPane.contents === retiring, self.shownPeek == nil,
          self.split == nil
        else {
          return
        }
        self.otherPane.setContents(nil)
        self.otherPane.blur.setRadius(0, duration: 0)
        self.layoutPanes()
      }
    }
  }

  /// The card goes as a snapshot of the closed page, or else as the window's
  /// background, as the page behind comes back.
  private func animatePeekClosing(_ peek: FiberPeek, cardFrame: NSRect?) {
    showPeekEffects(animated: true)
    var card = closingPeekCard.flatMap {
      $0.tabID == peek.peekTabID ? $0.view : nil
    }
    closingPeekCard = nil
    if card == nil, let cardFrame {
      card = makePeekSnapshot(nil, frame: cardFrame)
    }
    guard let card, let layer = card.layer else {
      return
    }
    let cardFrame = card.frame
    CATransaction.begin()
    CATransaction.setCompletionBlock {
      MainActor.assumeIsolated { card.removeFromSuperview() }
    }
    layer.opacity = 0
    let fade = CABasicAnimation(keyPath: "opacity")
    fade.fromValue = 1
    fade.toValue = 0
    fade.duration = 0.22
    fade.timingFunction = CAMediaTimingFunction(name: .easeIn)
    let shrink = CABasicAnimation(keyPath: "transform")
    shrink.fromValue = CATransform3DIdentity
    shrink.toValue = PeekLayout.transform(
      from: cardFrame,
      to: cardFrame.insetBy(
        dx: cardFrame.width * 0.04, dy: cardFrame.height * 0.04),
      anchor: layer.anchorPoint)
    shrink.duration = fade.duration
    shrink.timingFunction = CAMediaTimingFunction(name: .easeIn)
    layer.add(fade, forKey: "fade")
    layer.add(shrink, forKey: "shrink")
    CATransaction.commit()
  }

  private static let closingPeekTimeout: TimeInterval = 1

  private func makePeekSnapshot(_ snapshot: NSImage?, frame: NSRect) -> NSView
  {
    let card = NSView(frame: frame)
    card.wantsLayer = true
    pageView.addSubview(card)
    guard let layer = card.layer else {
      return card
    }
    layer.masksToBounds = true
    layer.cornerRadius = Self.pageCornerRadius
    layer.cornerCurve = .continuous
    if let snapshot {
      layer.contents = snapshot
      layer.contentsGravity = .resizeAspectFill
    } else {
      card.effectiveAppearance.performAsCurrentDrawingAppearance {
        layer.backgroundColor = window.backgroundColor.cgColor
      }
    }
    return card
  }

  /// As a click on the page behind the card, or its Close.
  private func closeShownPeek() {
    if let peek = shownPeek {
      actions?.closeTab(withID: peek.peekTabID)
    }
  }

  private func isFirstResponder(in view: NSView) -> Bool {
    (window.firstResponder as? NSView)?.isDescendant(of: view) ?? false
  }

  // MARK: Veil

  private static let fadeDuration: TimeInterval = 0.2
  /// How long a prompt bubble waits to see the page behind it, and how
  /// often it looks again while the page hasn't drawn.
  private static let backdropTimeout: TimeInterval = 0.3
  private static let backdropRetryInterval: TimeInterval = 0.05

  /// Draws the veil to `amount` (see Veil); it stays fully drawn while
  /// something's over it.
  func setVeil(
    _ amount: CGFloat, duration: TimeInterval,
    timing: CAMediaTimingFunctionName = .easeInEaseOut
  ) {
    veil.setAmount(
      veilContent == nil ? amount : 1, duration: duration, timing: timing)
  }

  /// Shows `veilContent` over the veil, in place of any other (whose
  /// onRemoved is called), and brings the window forward: it may have faded
  /// out as the user quit.
  func present(_ veilContent: any VeilContent) {
    if let replaced = self.veilContent {
      replaced.removeFromSuperview()
      replaced.onRemoved?()
    }
    // Closed first, so it's what had the keyboard before the popup that gets
    // it back once the veil's down.
    extensionsController.closePopup()
    if self.veilContent == nil {
      responderBeforeVeilContent = window.firstResponder
    }
    self.veilContent = veilContent
    openedTabNotice.dismiss()
    pressAgainNotice.dismiss()
    closeOmnibar()
    closeCommandPalette()
    replaceTabOverlay()

    let content = window.contentView!
    veilContent.frame = content.bounds
    veilContent.autoresizingMask = [.width, .height]
    veilContent.alphaValue = 0
    content.addSubview(veilContent)
    setVeil(1, duration: 0.25, timing: .easeOut)
    NSAnimationContext.runAnimationGroup { context in
      context.duration = Self.fadeDuration
      veilContent.animator().alphaValue = 1
      if window.alphaValue < 1 {
        window.animator().alphaValue = 1
      }
    }
    window.makeKeyAndOrderFront(nil)
    window.makeFirstResponder(veilContent.initialFirstResponder ?? veilContent)
  }

  /// Takes `veilContent` down, if it's still up, returning focus to where it
  /// was, and lifts the veil.
  func dismiss(_ veilContent: any VeilContent) {
    guard veilContent === self.veilContent else {
      return
    }
    self.veilContent = nil
    if let responder = window.firstResponder as? NSView,
      responder.isDescendant(of: veilContent)
    {
      window.makeFirstResponder(responderBeforeVeilContent)
    }
    NSAnimationContext.runAnimationGroup { context in
      context.duration = Self.fadeDuration
      veilContent.animator().alphaValue = 0
    } completionHandler: {
      MainActor.assumeIsolated { veilContent.removeFromSuperview() }
    }
    veil.setAmount(0, duration: 0.25, timing: .easeOut)
  }

  // MARK: Prompt bubbles

  /// Shows `bubble` over the page while tab `tabID` is active, or else as the
  /// window's own, over whichever tab is and brought forward, in place of any
  /// other of the tab's or window's (whose onRemoved is called).
  func present(_ bubble: PromptBubble, forTabWithID tabID: Int?) {
    let replaced: PromptBubble?
    if let tabID {
      replaced = tabBubbles.updateValue(bubble, forKey: tabID)
    } else {
      replaced = windowBubble
      windowBubble = bubble
    }
    if let replaced {
      takeDown(replaced)
      replaced.onRemoved?()
    }
    bubble.frame = controlsView.bounds
    bubble.autoresizingMask = [.width, .height]
    controlsView.addSubview(bubble)
    // Sized to the page now, for where it opens (see measureBackdrop).
    bubble.layoutSubtreeIfNeeded()
    if tabID == nil {
      openedTabNotice.dismiss()
      closeOmnibar()
      closeCommandPalette()
      replaceTabOverlay()
      window.makeKeyAndOrderFront(nil)
    }
    updatePromptBubbles()
  }

  /// Takes `bubble` down, if it's still up.
  func dismiss(_ bubble: PromptBubble) {
    if windowBubble === bubble {
      windowBubble = nil
    } else if let tabID = tabBubbles.first(where: { $0.value === bubble })?.key
    {
      tabBubbles[tabID] = nil
    } else {
      return
    }
    takeDown(bubble)
    updatePromptBubbles()
  }

  /// The bubble over the page: the window's, or the active tab's.
  private var shownBubble: PromptBubble? {
    windowBubble ?? tabBubbles[activeTabID]
  }

  /// Shows the window's bubble or the active tab's, and hides the others.
  /// The one shown takes the keyboard as it shows, and again as its window
  /// switches tabs under it.
  private func updatePromptBubbles(didSwitchTabs: Bool = false) {
    let shown = shownBubble
    for bubble in tabBubbles.values + [windowBubble].compactMap(\.self)
    where bubble !== shown {
      if bubble.hasKeyboard {
        actions?.focusPage()
      }
      bubble.hide()
    }
    guard let shown else {
      return
    }
    if shown.isShown {
      if didSwitchTabs {
        giveKeyboardSoon(to: shown)
      }
      return
    }
    guard !shown.isMeasuringBackdrop else {
      return
    }
    // An extension's popup mustn't cover what the page or Chrome is asking.
    extensionsController.closePopup()
    shown.isMeasuringBackdrop = true
    returnFromQuit()
    measureBackdrop(behind: shown) { [weak self, weak shown] in
      shown?.isMeasuringBackdrop = false
      guard let self, let shown, shown === self.shownBubble, !shown.isShown
      else {
        return
      }
      shown.show()
      self.giveKeyboardSoon(to: shown)
    }
  }

  /// Once the page has taken the keyboard, if it's becoming active.
  private func giveKeyboardSoon(to bubble: PromptBubble) {
    DispatchQueue.main.async { [weak self, weak bubble] in
      MainActor.assumeIsolated {
        guard let self, let bubble, bubble === self.shownBubble else {
          return
        }
        self.giveKeyboard(to: bubble)
      }
    }
  }

  /// Sets `bubble`'s glass for how light the page behind it is, then calls
  /// `ready`, or calls it anyway if the page hasn't drawn in time.
  private func measureBackdrop(
    behind bubble: PromptBubble, then ready: @escaping () -> Void
  ) {
    // Until the page is seen: light glass reads over anything.
    bubble.setBackdropLightness(100)
    let once = Once(ready)
    captureBackdrop(
      of: bubble, until: Date(timeIntervalSinceNow: Self.backdropTimeout),
      then: once)
    DispatchQueue.main.asyncAfter(deadline: .now() + Self.backdropTimeout) {
      MainActor.assumeIsolated { once.run() }
    }
  }

  /// Captures the page for `bubble`'s glass, again a moment later while it
  /// hasn't drawn (as it commits, say), until `deadline`.
  private func captureBackdrop(
    of bubble: PromptBubble, until deadline: Date, then once: Once
  ) {
    let contentsView = contentsView
    actions?.capturePageThumbnail { [weak self, weak bubble] thumbnail in
      MainActor.assumeIsolated {
        guard let self, let bubble, !once.hasRun,
          self.contentsView === contentsView
        else {
          return
        }
        guard let thumbnail else {
          guard Date() < deadline else {
            return
          }
          DispatchQueue.main.asyncAfter(
            deadline: .now() + Self.backdropRetryInterval
          ) { [weak self, weak bubble] in
            MainActor.assumeIsolated {
              guard let bubble else {
                return
              }
              self?.captureBackdrop(of: bubble, until: deadline, then: once)
            }
          }
          return
        }
        if let lightness = Dimming.lightness(
          of: thumbnail, in: bubble.openRegion)
        {
          bubble.setBackdropLightness(lightness)
        }
        once.run()
      }
    }
  }

  /// Bubbles of tabs that closed, or left the window, go unanswered.
  private func removeClosedTabsBubbles() {
    let tabIDs = Set(windowTabs.map(\.tabID))
    for (tabID, bubble) in tabBubbles where !tabIDs.contains(tabID) {
      tabBubbles[tabID] = nil
      bubble.removeFromSuperview()
      bubble.onRemoved?()
    }
  }

  /// Gives `bubble` the keyboard, unless something over the page has it: the
  /// omnibar, say.
  private func giveKeyboard(to bubble: PromptBubble) {
    let responder = window.firstResponder
    guard
      responder == nil || responder === window
        || (responder as? NSView)?.isDescendant(of: contentArea) == true
    else {
      return
    }
    bubble.takeKeyboard()
  }

  private static func isClick(_ event: NSEvent?) -> Bool {
    switch event?.type {
    case .leftMouseDown, .rightMouseDown, .otherMouseDown: true
    default: false
    }
  }

  /// Folds `bubble` away, giving the keyboard back to the tab if it has it.
  private func takeDown(_ bubble: PromptBubble) {
    if bubble.hasKeyboard {
      actions?.restoreFocus()
    }
    bubble.leave()
  }

  /// Brings the window back for a bubble, if a quit faded it out (see
  /// QuitHold), lifting the veil the quit drew.
  private func returnFromQuit() {
    guard window.alphaValue < 1 else {
      return
    }
    if veilContent == nil {
      veil.setAmount(0, duration: 0.25, timing: .easeOut)
    }
    NSAnimationContext.runAnimationGroup { context in
      context.duration = Self.fadeDuration
      window.animator().alphaValue = 1
    }
  }

  func beginHistorySwipe(
    in direction: FiberHistorySwipeDirection, snapshot: NSImage?
  ) {
    // In a split, the page moves within its side, and a peek's within its
    // card.
    if isSplitShown || isPeekShown, let page = activePane.contents {
      historySwipe.setPage(area: activePane, page: page)
    } else {
      historySwipe.setPage(area: pageArea, page: pageView)
    }
    historySwipe.begin(direction: direction, snapshot: snapshot)
  }

  func updateHistorySwipe(_ progress: Double) {
    historySwipe.update(progress: progress)
  }

  func releaseHistorySwipe(_ completion: @escaping (Bool) -> Void) {
    historySwipe.release(completion)
  }

  func endHistorySwipeNavigating(_ navigating: Bool) {
    historySwipe.end(navigating: navigating)
  }

  func finishHistorySwipeNavigation() {
    historySwipe.finish()
  }

  /// Opens the omnibar, where the browser puts the page's URL.
  private func showOmnibar() {
    omnibar.focus(userInitiated: true)
  }

  private func closeOmnibar() {
    guard madeOmnibar?.isOpen == true else {
      return
    }
    omnibar.close()
    actions?.focusPage()
  }

  /// Not while the veil's up, or a page is fullscreen.
  fileprivate var canShowCommandPalette: Bool {
    veilContent == nil && !isPageFullScreen
  }

  /// Not while the veil's up, for what the switcher would replace.
  var canShowProfileSwitcher: Bool {
    veilContent == nil
  }

  func showCommandPalette() {
    if canShowCommandPalette {
      makeCommandPalette()?.open()
    }
  }

  /// Most windows never open it. Nil until the window has its actions.
  private func makeCommandPalette() -> CommandPalette? {
    if let commandPalette {
      return commandPalette
    }
    guard let actions, let content = window.contentView else {
      return nil
    }
    let palette = CommandPalette(
      index: tabIndex as? TabIndex ?? TabIndex(), actions: actions)
    palette.setWindowTabs(windowTabs, activeTabID: activeTabID)
    palette.view.frame = content.bounds
    palette.view.autoresizingMask = [.width, .height]
    content.addSubview(palette.view, positioned: .above, relativeTo: omnibar.view)
    palette.onOpen = { [weak self] in
      self?.openedTabNotice.dismiss()
      self?.madeOmnibar?.close()
      self?.extensionsController.closePopup()
      self?.replaceTabOverlay()
    }
    palette.onDismiss = { [weak self] in self?.closeCommandPalette() }
    palette.view.onShowOrHide = { [weak self] in
      self?.schedulePanelDimmingUpdate()
    }
    commandPalette = palette
    return palette
  }

  fileprivate func toggleCommandPalette() {
    if commandPalette?.isOpen == true {
      closeCommandPalette()
    } else {
      showCommandPalette()
    }
  }

  private func closeCommandPalette() {
    guard let commandPalette, commandPalette.isOpen else {
      return
    }
    commandPalette.close()
    actions?.focusPage()
  }

  /// The browser focuses the page when something else navigates it (the
  /// About item in the app menu, say), or an extension's popup as it opens,
  /// and the omnibar and command palette give way, as Chrome's omnibox does.
  fileprivate func firstResponderDidChange() {
    madeFindBar?.firstResponderDidChange()
    if let bubble = shownBubble {
      if bubble.model.hasKeyboard, !bubble.hasKeyboard,
        isFirstResponder(in: contentArea), !Self.isClick(NSApp.currentEvent)
      {
        // Only a click gives the page the keyboard back from a bubble: Chrome
        // focuses a page as it loads, which its tab-modal dialogs block.
        DispatchQueue.main.async { [weak self, weak bubble] in
          MainActor.assumeIsolated {
            guard let bubble, bubble === self?.shownBubble else {
              return
            }
            bubble.takeKeyboard()
          }
        }
      } else {
        bubble.firstResponderDidChange()
      }
    }
    let pages = [
      contentsView, otherPane.contents, devTools?.view, extensionPopups,
    ].compactMap { $0 }
    guard pages.contains(where: isFirstResponder(in:)) else {
      return
    }
    madeOmnibar?.close()
    commandPalette?.close()
  }

  // MARK: Active browser

  private enum ActiveBrowser {
    case none
    case window
    case extensionWindow(ExtensionWindowBubble)

    func isSame(as other: ActiveBrowser) -> Bool {
      switch (self, other) {
      case (.none, .none), (.window, .window):
        true
      case (.extensionWindow(let a), .extensionWindow(let b)):
        a === b
      default:
        false
      }
    }
  }

  /// Tells the browsers which of them the user is in, as focus moves between
  /// the page and extension windows' pages, and the window becomes or stops
  /// being main.
  fileprivate func updateActiveBrowser() {
    let next: ActiveBrowser =
      if !window.isMainWindow {
        .none
      } else if let bubble = extensionBubbles.bubble(
        containing: window.firstResponder)
      {
        .extensionWindow(bubble)
      } else {
        .window
      }
    guard !next.isSame(as: activeBrowser) else {
      return
    }
    let previous = activeBrowser
    activeBrowser = next
    switch previous {
    case .none: break
    case .window: actions?.windowDidResignMain()
    case .extensionWindow(let bubble): bubble.didResignActive()
    }
    switch next {
    case .none: break
    case .window: actions?.windowDidBecomeMain()
    case .extensionWindow(let bubble): bubble.didBecomeActive()
    }
  }
}

extension BrowserWindowController: NSWindowDelegate {
  // Closing goes through the browser, which runs unload handlers and closes
  // the tabs first; the window really closes when its owner is done with it.
  func windowShouldClose(_ sender: NSWindow) -> Bool {
    // A startup window no browser took over has nothing to close first.
    guard let actions else {
      return true
    }
    // What's over the veil is waiting on the user first.
    if veilContent == nil {
      actions.windowShouldClose()
    }
    return false
  }

  func windowWillReturnFieldEditor(_ sender: NSWindow, to client: Any?)
    -> Any?
  {
    guard let madeOmnibar, client as? NSTextField === madeOmnibar.view.field
    else {
      return nil
    }
    return madeOmnibar.fieldEditor
  }

  func windowDidBecomeMain(_ notification: Notification) {
    updateActiveBrowser()
  }

  func windowWillClose(_ notification: Notification) {
    // What was waiting on the user goes unanswered.
    if let veilContent {
      self.veilContent = nil
      veilContent.onRemoved?()
    }
    let bubbles = tabBubbles.values + [windowBubble].compactMap(\.self)
    tabBubbles = [:]
    windowBubble = nil
    for bubble in bubbles {
      bubble.onRemoved?()
    }
    extensionsController.windowWillClose()
  }

  func windowDidResignMain(_ notification: Notification) {
    updateActiveBrowser()
  }

  // Its key-up goes elsewhere.
  func windowDidResignKey(_ notification: Notification) {
    keyPassthroughBubble.releaseEscape()
  }

  func windowWillEnterFullScreen(_ notification: Notification) {
    updateWindowControls(animated: false)
    updatePageCorners(windowFullScreen: true)
  }

  func windowWillExitFullScreen(_ notification: Notification) {
    updatePageCorners(windowFullScreen: false)
  }

  func windowDidEnterFullScreen(_ notification: Notification) {
    actions?.windowDidChangeFullScreen()
  }

  func windowDidExitFullScreen(_ notification: Notification) {
    placeExtensionPopups()
    updateWindowControls(animated: true)
    actions?.windowDidChangeFullScreen()
  }

  func windowDidMove(_ notification: Notification) {
    actions?.windowDidChangeFrame()
  }

  func windowDidResize(_ notification: Notification) {
    if !window.inLiveResize {
      actions?.windowDidChangeFrame()
    }
  }

  func windowDidEndLiveResize(_ notification: Notification) {
    actions?.windowDidChangeFrame()
  }
}

/// Sends menu actions that nothing in the responder chain handles to the
/// window's actions, so the main menu acts on this window's browser while
/// it's key. Show Tabs (-toggleToolbarShown:) toggles the tab overlay.
private final class BrowserWindow: NSWindow, FiberWindowMenuActions {
  /// kVK_Escape.
  private static let escapeKeyCode: UInt16 = 0x35

  weak var menuActionTarget: (any FiberWindowActions)?
  weak var controller: BrowserWindowController?

  // Before the page with focus sees the shortcut.
  override func performKeyEquivalent(with event: NSEvent) -> Bool {
    if menuActionTarget?.performReservedKeyEquivalent(event) == true {
      return true
    }
    return super.performKeyEquivalent(with: event)
  }

  override func sendEvent(_ event: NSEvent) {
    if event.type == .keyDown || event.type == .keyUp,
      event.keyCode == Self.escapeKeyCode
    {
      controller?.escapeKeyDidChange(event)
    }
    super.sendEvent(event)
  }

  override func toggleToolbarShown(_ sender: Any?) {
    controller?.toggleTabOverlay()
  }

  // Focus moving into or out of an extension window's page changes which
  // browser is active.
  override func makeFirstResponder(_ responder: NSResponder?) -> Bool {
    if controller?.tabOverlayKeepsKeyboard(from: responder) == true {
      return false
    }
    let changed = super.makeFirstResponder(responder)
    controller?.updateActiveBrowser()
    controller?.firstResponderDidChange()
    return changed
  }

  func toggleCommandPalette(_ sender: Any?) {
    controller?.toggleCommandPalette()
  }

  func toggleKeyPassthrough(_ sender: Any?) {
    controller?.toggleKeyPassthrough()
  }

  override func validateMenuItem(_ item: NSMenuItem) -> Bool {
    switch item.action {
    case #selector(toggleToolbarShown(_:)):
      let isOpen = controller?.tabOverlay.isOpen ?? false
      item.title = isOpen ? "Hide Tabs" : "Show Tabs"
      return isOpen || controller?.canShowTabOverlay == true
    case #selector(toggleCommandPalette(_:)):
      return controller?.canShowCommandPalette ?? false
    case #selector(toggleKeyPassthrough(_:)):
      let isOn = controller?.hasKeyPassthrough ?? false
      item.state = isOn ? .on : .off
      return isOn || menuActionTarget?.canRun(.keyPassthrough) == true
    default:
      return super.validateMenuItem(item)
    }
  }

  // NSWindow's private factory for its frame view, which lays out the
  // traffic lights (see WindowFrame).
  @objc(frameViewClassForStyleMask:)
  class func frameViewClass(forStyleMask styleMask: UInt) -> AnyClass {
    let selector = #selector(frameViewClass(forStyleMask:))
    typealias Factory = @convention(c) (AnyClass, Selector, UInt) -> AnyClass
    guard let method = class_getClassMethod(NSWindow.self, selector) else {
      return NSView.self
    }
    let base: AnyClass = unsafeBitCast(
      method_getImplementation(method), to: Factory.self)(
      self, selector, styleMask)
    return WindowFrame.frameViewClass(
      base: base, layout: BrowserWindowController.windowControlsLayout)
  }

  override func supplementalTarget(forAction action: Selector, sender: Any?)
    -> Any?
  {
    if let menuActionTarget, menuActionTarget.responds(to: action) {
      return menuActionTarget
    }
    return super.supplementalTarget(forAction: action, sender: sender)
  }
}

/// Holds views over the page without taking the clicks they don't.
private final class PassthroughView: NSView {
  override func hitTest(_ point: NSPoint) -> NSView? {
    let view = super.hitTest(point)
    return view === self ? nil : view
  }
}

/// A call made the first time it's asked for.
@MainActor
private final class Once {
  private var call: (() -> Void)?
  private(set) var hasRun = false

  init(_ call: @escaping () -> Void) {
    self.call = call
  }

  func run() {
    let call = call
    self.call = nil
    hasRun = true
    call?()
  }
}
