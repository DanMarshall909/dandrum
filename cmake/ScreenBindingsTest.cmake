# The screen-bindings round trip: the generated page client, host dispatch and Rust interface of
# tests/screen-bindings/bindings.json, with a Rust core of one hand-written file per call. A Node test drives
# the host program through the generated client, so a value travels page -> C++ -> Rust and back.
set(SCREEN_BINDINGS_FIXTURE ${CMAKE_CURRENT_SOURCE_DIR}/tests/screen-bindings)
set(SCREEN_BINDINGS_CORE_LIB ${CMAKE_CURRENT_BINARY_DIR}/rust-products/release/libdandrum_screen_bindings_fixture.a)
file(GLOB_RECURSE SCREEN_BINDINGS_CORE_SOURCES CONFIGURE_DEPENDS ${SCREEN_BINDINGS_FIXTURE}/core/src/*.rs)
add_custom_target(dandrum-screen-bindings-fixture-rust
    BYPRODUCTS ${SCREEN_BINDINGS_CORE_LIB}
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} build --release --locked --manifest-path ${SCREEN_BINDINGS_FIXTURE}/core/Cargo.toml
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    DEPENDS ${SCREEN_BINDINGS_FIXTURE}/core/Cargo.toml ${SCREEN_BINDINGS_FIXTURE}/core/Cargo.lock
            ${SCREEN_BINDINGS_CORE_SOURCES} ${SCREEN_BINDINGS_FIXTURE}/generated/bindings.rs
    COMMENT "Building the screen-bindings fixture core")
add_library(dandrum_screen_bindings_fixture_core STATIC IMPORTED GLOBAL)
set_target_properties(dandrum_screen_bindings_fixture_core PROPERTIES IMPORTED_LOCATION ${SCREEN_BINDINGS_CORE_LIB})
add_dependencies(dandrum_screen_bindings_fixture_core dandrum-screen-bindings-fixture-rust)

add_executable(dandrum-screen-bindings-host ${SCREEN_BINDINGS_FIXTURE}/Host.cpp)
target_include_directories(dandrum-screen-bindings-host PRIVATE ${SCREEN_BINDINGS_FIXTURE}/generated)
target_compile_definitions(dandrum-screen-bindings-host PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0)
target_link_libraries(dandrum-screen-bindings-host
    PRIVATE dandrum_screen_bindings_fixture_core juce::juce_core
    PUBLIC juce::juce_recommended_config_flags juce::juce_recommended_warning_flags)

# The host's side of an event: the timer every Dandrum host uses takes it from Rust on the message thread.
add_executable(dandrum-screen-event-pump-test tests/cpp/ScreenEventPumpTest.cpp)
target_include_directories(dandrum-screen-event-pump-test PRIVATE ${SCREEN_BINDINGS_FIXTURE}/generated src/juce-web)
target_compile_definitions(dandrum-screen-event-pump-test PRIVATE
    JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0 JUCE_MODAL_LOOPS_PERMITTED=1)
target_link_libraries(dandrum-screen-event-pump-test
    PRIVATE dandrum_screen_bindings_fixture_core juce::juce_events
    PUBLIC juce::juce_recommended_config_flags juce::juce_recommended_warning_flags)
add_test(NAME screen-event-pump COMMAND dandrum-screen-event-pump-test)
set_tests_properties(screen-event-pump PROPERTIES TIMEOUT 60)

if(DANDRUM_NODE_EXECUTABLE)
    add_test(NAME screen-bindings-round-trip
        COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${CMAKE_CURRENT_SOURCE_DIR}/tests/js/ScreenBindingsRoundTripTest.mjs)
    set_tests_properties(screen-bindings-round-trip PROPERTIES
        ENVIRONMENT "DANDRUM_SCREEN_BINDINGS_HOST=$<TARGET_FILE:dandrum-screen-bindings-host>")
    add_test(NAME screen-bindings-current
        COMMAND ${DANDRUM_NODE_EXECUTABLE} ${CMAKE_CURRENT_SOURCE_DIR}/scripts/generate-screen-bindings.mjs
                ${SCREEN_BINDINGS_FIXTURE}/bindings.json --check
        WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR})
    # Dandrum's own screen calls: the C++ dispatch every host of a product's screen answers them through.
    add_test(NAME screen-built-in-calls-current
        COMMAND ${DANDRUM_NODE_EXECUTABLE} ${CMAKE_CURRENT_SOURCE_DIR}/scripts/generate-screen-bindings.mjs
                ${CMAKE_CURRENT_SOURCE_DIR}/src/juce-web/screen-bindings.json --host-implemented --check
        WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR})
endif()
