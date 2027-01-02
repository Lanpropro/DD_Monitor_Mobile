import Darwin
import UIKit
import XCTest
@testable import Runner

class RunnerTests: XCTestCase {
  @MainActor
  func testDockDefersOnlyBottomEdgeAndReturnsItToUIKit() throws {
    let controller = try XCTUnwrap(WallViewController.current)
    let original = controller.defersBottomGesture
    defer { controller.defersBottomGesture = original }

    controller.defersBottomGesture = true
    XCTAssertEqual(controller.preferredScreenEdgesDeferringSystemGestures, .bottom)
    XCTAssertFalse(controller.prefersHomeIndicatorAutoHidden)
    controller.defersBottomGesture = false
    XCTAssertEqual(controller.preferredScreenEdgesDeferringSystemGestures, [])
    XCTAssertFalse(controller.prefersHomeIndicatorAutoHidden)
  }

  func testBrightnessRestoresOnlyOncePerForegroundSession() {
    var brightness = BrightnessOverride()
    XCTAssertEqual(brightness.apply("brightness:0.4", current: 0.7), 0.4)
    XCTAssertEqual(brightness.apply("brightness:-1", current: 0.4), 0.01)
    XCTAssertEqual(brightness.restore(), 0.7)
    XCTAssertNil(brightness.restore())
    XCTAssertEqual(brightness.apply("brightness:2", current: 0.3), 1)
    XCTAssertEqual(brightness.restore(), 0.3)
  }

  func testInvalidCommandsDoNotCaptureBrightness() {
    var brightness = BrightnessOverride()
    for command in ["volume:0.5", "brightness:", "brightness:nan", "brightness:inf"] {
      XCTAssertNil(brightness.apply(command, current: 0.5))
    }
    XCTAssertNil(brightness.restore())
  }

  func testRustBridgeIsVisibleInTheRunningProcess() throws {
    let process = try XCTUnwrap(dlopen(nil, RTLD_NOW))
    defer { dlclose(process) }
    for symbol in [
      "frb_get_rust_content_hash", "frb_init_frb_dart_api_dl", "store_dart_post_cobject",
      "frb_create_shutdown_callback", "frb_pde_ffi_dispatcher_primary",
      "frb_pde_ffi_dispatcher_sync", "frb_dart_fn_deliver_output",
      "frb_dart_opaque_dart2rust_encode", "frb_dart_opaque_rust2dart_decode",
      "frb_dart_opaque_drop_thread_box_persistent_handle", "frb_rust_vec_u8_new",
      "frb_rust_vec_u8_resize", "frb_rust_vec_u8_free", "frb_free_wire_sync_rust2dart_sse",
      "frb_free_wire_sync_rust2dart_dco",
    ] {
      XCTAssertNotNil(dlsym(process, symbol), symbol)
    }
  }
}
