/// Runs a closure at once. The Mac app calls it by this name with a closure that belongs to the main thread; see `assumeMain`.
@_silgen_name("waraq_run_now") public func runNow(_ body: () -> Void) { body() }
