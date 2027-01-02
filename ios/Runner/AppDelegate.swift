import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private var brightness = BrightnessOverride()

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    NotificationCenter.default.addObserver(
      self, selector: #selector(restoreBrightness(_:)),
      name: UIScene.didEnterBackgroundNotification, object: nil
    )
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    let channel = FlutterMethodChannel(
      name: "ddmonitor/platform", binaryMessenger: engineBridge.applicationRegistrar.messenger()
    )
    channel.setMethodCallHandler { [weak self] call, result in
      if call.method == "deferBottomGesture", let enabled = call.arguments as? Bool {
        WallViewController.current?.defersBottomGesture = enabled
        result(nil)
        return
      }
      guard call.method == "command", let command = call.arguments as? String,
        command.hasPrefix(BrightnessOverride.prefix)
      else {
        result(FlutterMethodNotImplemented)
        return
      }
      // Ignore gestures queued just before the scene went into the background.
      guard let self,
        let scene = UIApplication.shared.connectedScenes.first(where: {
          $0.activationState == .foregroundActive
        }) as? UIWindowScene
      else {
        result(nil)
        return
      }
      guard let value = self.brightness.apply(command, current: scene.screen.brightness) else {
        result(FlutterError(code: "brightness", message: "Invalid brightness", details: nil))
        return
      }
      scene.screen.brightness = value
      result(nil)
    }
  }

  @objc private func restoreBrightness(_ notification: Notification) {
    guard let scene = notification.object as? UIWindowScene, let value = brightness.restore() else {
      return
    }
    scene.screen.brightness = value
  }
}

// The single Runner scene shares its screen brightness with other apps.
struct BrightnessOverride {
  static let prefix = "brightness:"
  private var original: CGFloat?

  mutating func apply(_ command: String, current: CGFloat) -> CGFloat? {
    guard command.hasPrefix(Self.prefix), let value = Double(command.dropFirst(Self.prefix.count)),
      value.isFinite
    else { return nil }
    if original == nil { original = current }
    return CGFloat(min(1, max(0.01, value)))
  }

  mutating func restore() -> CGFloat? {
    defer { original = nil }
    return original
  }
}
