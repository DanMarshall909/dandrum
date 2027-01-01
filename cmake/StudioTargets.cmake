# The studio host: an app that opens a folder of patches, a script and pages, and builds nothing in it.
# Its pages and script are served by the Node package web/studio-runtime, installed with
#   npm ci --prefix web/studio-runtime

set(STUDIO_DIR ${CMAKE_CURRENT_SOURCE_DIR}/src/studio)
set(STUDIO_LIB ${CMAKE_CURRENT_BINARY_DIR}/rust-products/release/libdandrum_studio.a)
file(GLOB_RECURSE STUDIO_SOURCES CONFIGURE_DEPENDS ${STUDIO_DIR}/src/*.rs)
add_custom_target(dandrum-studio-rust
    BYPRODUCTS ${STUDIO_LIB}
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} build --release --locked --manifest-path ${STUDIO_DIR}/Cargo.toml
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    DEPENDS ${STUDIO_DIR}/Cargo.toml ${STUDIO_DIR}/Cargo.lock ${STUDIO_SOURCES} ${NOTE_SCHEDULER_SOURCES}
    COMMENT "Building the studio core")
add_library(dandrum_studio STATIC IMPORTED GLOBAL)
set_target_properties(dandrum_studio PROPERTIES
    IMPORTED_LOCATION ${STUDIO_LIB}
    # It holds the note scheduler, and its header names the scheduler's.
    INTERFACE_INCLUDE_DIRECTORIES "${STUDIO_DIR};${NOTE_SCHEDULER_DIR}")
add_dependencies(dandrum_studio dandrum-studio-rust)

add_test(NAME studio-tests
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} test --locked --manifest-path ${STUDIO_DIR}/Cargo.toml)
add_test(NAME studio-clippy
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} clippy --locked --manifest-path ${STUDIO_DIR}/Cargo.toml --all-targets -- -D warnings)
set_tests_properties(studio-tests studio-clippy PROPERTIES TIMEOUT 1200)

set(STUDIO_HOST_SOURCES
    src/studio-host/StudioDescription.cpp
    src/studio-host/StudioPlayer.cpp
    src/studio-host/StudioRender.cpp
    src/studio-host/StudioSession.cpp)
function(dandrum_configure_studio_host target)
    dandrum_configure_patch_player(${target} ${ARGN})
    target_sources(${target} PRIVATE ${STUDIO_HOST_SOURCES})
    target_include_directories(${target} PRIVATE src/studio-host)
    target_link_libraries(${target} PRIVATE dandrum_studio juce::juce_dsp)
endfunction()

add_executable(dandrum-studio-player-test tests/cpp/StudioPlayerTest.cpp)
dandrum_configure_studio_host(dandrum-studio-player-test)
add_test(NAME studio-player COMMAND dandrum-studio-player-test)
set_tests_properties(studio-player PROPERTIES TIMEOUT 120)

add_executable(dandrum-studio-watcher-test tests/cpp/StudioWatcherTest.cpp)
dandrum_configure_studio_host(dandrum-studio-watcher-test)
add_test(NAME studio-watcher COMMAND dandrum-studio-watcher-test)

add_executable(dandrum-studio-log-test tests/cpp/StudioLogTest.cpp)
dandrum_configure_studio_host(dandrum-studio-log-test)
add_test(NAME studio-log COMMAND dandrum-studio-log-test)

# The spans a script is asked for. It needs nothing of the host's.
add_executable(dandrum-look-ahead-test tests/cpp/LookAheadTest.cpp)
target_include_directories(dandrum-look-ahead-test PRIVATE src/studio-host)
target_compile_definitions(dandrum-look-ahead-test PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0)
target_link_libraries(dandrum-look-ahead-test PRIVATE juce::juce_core juce::juce_recommended_config_flags
    juce::juce_recommended_warning_flags)
add_test(NAME studio-look-ahead COMMAND dandrum-look-ahead-test)

if(DANDRUM_NODE_EXECUTABLE AND NOT DANDRUM_NATIVE_ONLY)
    # Real scripts in a real Node program, and what is heard of them.
    add_executable(dandrum-studio-session-test tests/cpp/StudioSessionTest.cpp)
    dandrum_configure_studio_host(dandrum-studio-session-test)
    target_compile_definitions(dandrum-studio-session-test PRIVATE DANDRUM_NODE="${DANDRUM_NODE_EXECUTABLE}"
        DANDRUM_STUDIO_RUNTIME="${CMAKE_CURRENT_SOURCE_DIR}/web/studio-runtime"
        DANDRUM_SCAFFOLD="${CMAKE_CURRENT_SOURCE_DIR}/scaffold")
    add_test(NAME studio-session COMMAND dandrum-studio-session-test)
    set_tests_properties(studio-session PROPERTIES TIMEOUT 120)

    # The app itself.
    set(STUDIO_RUNTIME_DEFINITIONS DANDRUM_NODE="${DANDRUM_NODE_EXECUTABLE}"
        DANDRUM_STUDIO_RUNTIME="${CMAKE_CURRENT_SOURCE_DIR}/web/studio-runtime")
    juce_add_gui_app(dandrum-studio COMPANY_NAME Dandrum PRODUCT_NAME dandrum-studio
        NEEDS_WEB_BROWSER TRUE NEEDS_WEBVIEW2 TRUE)
    target_sources(dandrum-studio PRIVATE src/studio-host/Main.cpp src/studio-host/StudioHost.cpp)
    dandrum_configure_studio_host(dandrum-studio BROWSER)
    target_link_libraries(dandrum-studio PRIVATE juce::juce_gui_extra)
    target_compile_definitions(dandrum-studio PRIVATE ${STUDIO_RUNTIME_DEFINITIONS}
        JUCE_APPLICATION_NAME_STRING="$<TARGET_PROPERTY:dandrum-studio,JUCE_PRODUCT_NAME>"
        JUCE_APPLICATION_VERSION_STRING="$<TARGET_PROPERTY:dandrum-studio,JUCE_VERSION>")

    # Renders by the app, read back from its files.
    add_executable(dandrum-studio-render-test tests/cpp/StudioRenderTest.cpp)
    dandrum_configure_studio_host(dandrum-studio-render-test)
    target_compile_definitions(dandrum-studio-render-test PRIVATE DANDRUM_STUDIO_APP="$<TARGET_FILE:dandrum-studio>"
        DANDRUM_SCAFFOLD="${CMAKE_CURRENT_SOURCE_DIR}/scaffold")
    add_dependencies(dandrum-studio-render-test dandrum-studio)
    add_test(NAME studio-render COMMAND dandrum-studio-render-test)
    set_tests_properties(studio-render PROPERTIES TIMEOUT 120)

    # The app's parts with real web views, a test sound device and a test keyboard.
    add_executable(dandrum-studio-host-test tests/cpp/StudioHostTest.cpp src/studio-host/StudioHost.cpp)
    dandrum_configure_studio_host(dandrum-studio-host-test BROWSER)
    target_compile_definitions(dandrum-studio-host-test PRIVATE ${STUDIO_RUNTIME_DEFINITIONS} JUCE_MODAL_LOOPS_PERMITTED=1
        DANDRUM_SCAFFOLD="${CMAKE_CURRENT_SOURCE_DIR}/scaffold")
    _dandrum_product_web_view_program(dandrum-studio-host-test)
    add_test(NAME studio-host COMMAND dandrum-studio-host-test)
    set_tests_properties(studio-host PROPERTIES LABELS "runtime" SKIP_RETURN_CODE 77 TIMEOUT 180 RUN_SERIAL TRUE
        ENVIRONMENT "NO_AT_BRIDGE=1")

    # Shows a page in a real web view and prints its text, for the tests of what a person would see.
    add_executable(dandrum-studio-page-viewer tests/cpp/StudioPageViewer.cpp)
    target_compile_definitions(dandrum-studio-page-viewer PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=1)
    _dandrum_product_web_view_program(dandrum-studio-page-viewer)
    add_test(NAME studio-runtime
        COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${CMAKE_CURRENT_SOURCE_DIR}/web/studio-runtime/tests/server.test.mjs)
    add_test(NAME studio-script-process
        COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${CMAKE_CURRENT_SOURCE_DIR}/web/studio-runtime/tests/process.test.mjs)
    set_tests_properties(studio-script-process PROPERTIES TIMEOUT 120)
    add_test(NAME studio-examples
        COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${CMAKE_CURRENT_SOURCE_DIR}/web/studio-runtime/tests/examples.test.mjs)
    set_tests_properties(studio-examples PROPERTIES TIMEOUT 120)
    set_tests_properties(studio-runtime PROPERTIES LABELS "runtime" TIMEOUT 120 RUN_SERIAL TRUE ENVIRONMENT
        "DANDRUM_STUDIO_PAGE_VIEWER=$<TARGET_FILE:dandrum-studio-page-viewer>;NO_AT_BRIDGE=1")
endif()
