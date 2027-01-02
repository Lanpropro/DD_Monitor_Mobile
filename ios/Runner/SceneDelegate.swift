import Flutter
import UIKit

class SceneDelegate: FlutterSceneDelegate {}

// Main.storyboard hosts one Flutter controller for this single-scene app.
final class WallViewController: FlutterViewController {
  static var current: WallViewController? {
    UIApplication.shared.connectedScenes.compactMap {
      ($0.delegate as? SceneDelegate)?.window?.rootViewController as? WallViewController
    }.first
  }

  var defersBottomGesture = false {
    didSet {
      if oldValue != defersBottomGesture {
        setNeedsUpdateOfScreenEdgesDeferringSystemGestures()
      }
    }
  }

  override var preferredScreenEdgesDeferringSystemGestures: UIRectEdge {
    defersBottomGesture ? .bottom : []
  }

  // Flutter's immersive mode normally asks UIKit to hide the home indicator.
  override var prefersHomeIndicatorAutoHidden: Bool { false }
}
