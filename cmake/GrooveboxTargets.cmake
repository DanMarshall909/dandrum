set(GROOVEBOX_CORE_DIR ${CMAKE_CURRENT_SOURCE_DIR}/src/groovebox-core)
set(GROOVEBOX_CORE_LIB ${CMAKE_CURRENT_BINARY_DIR}/rust-products/release/libdandrum_groovebox.a)
file(GLOB_RECURSE GROOVEBOX_CORE_SOURCES CONFIGURE_DEPENDS ${GROOVEBOX_CORE_DIR}/src/*.rs)
add_custom_target(dandrum-groovebox-rust
    BYPRODUCTS ${GROOVEBOX_CORE_LIB}
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} build --release --locked --manifest-path ${GROOVEBOX_CORE_DIR}/Cargo.toml
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    DEPENDS ${GROOVEBOX_CORE_DIR}/Cargo.toml ${GROOVEBOX_CORE_DIR}/Cargo.lock ${GROOVEBOX_CORE_SOURCES}
    COMMENT "Building the groovebox core")
add_library(dandrum_groovebox_core STATIC IMPORTED GLOBAL)
set_target_properties(dandrum_groovebox_core PROPERTIES IMPORTED_LOCATION ${GROOVEBOX_CORE_LIB})
add_dependencies(dandrum_groovebox_core dandrum-groovebox-rust)

set(GROOVEBOX_SOURCES
    src/groovebox/ClapPluginFormat.cpp
    src/groovebox/GrooveboxEngine.cpp
    src/groovebox/GrooveboxView.cpp
    src/groovebox/MidiSender.cpp
    src/groovebox/PluginChain.cpp
    src/groovebox/PluginLibrary.cpp)

function(dandrum_configure_groovebox target)
    target_sources(${target} PRIVATE ${GROOVEBOX_SOURCES})
    target_include_directories(${target} PRIVATE src/groovebox src/juce-plugin)
    target_compile_definitions(${target} PRIVATE
        JUCE_PLUGINHOST_VST3=1 JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0)
    target_link_libraries(${target}
        PRIVATE dandrum_groovebox_core dandrum-native-knob-fonts juce::juce_audio_utils
        PUBLIC juce::juce_recommended_config_flags juce::juce_recommended_warning_flags)
endfunction()

dandrum_configure_groovebox(dandrum-groovebox)
target_sources(dandrum-groovebox PRIVATE src/groovebox/GrooveboxDevices.cpp src/groovebox/Main.cpp)
target_compile_definitions(dandrum-groovebox PRIVATE
    JUCE_APPLICATION_NAME_STRING="$<TARGET_PROPERTY:dandrum-groovebox,JUCE_PRODUCT_NAME>"
    JUCE_APPLICATION_VERSION_STRING="$<TARGET_PROPERTY:dandrum-groovebox,JUCE_VERSION>")

add_test(NAME groovebox-core-tests
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} test --locked --manifest-path ${GROOVEBOX_CORE_DIR}/Cargo.toml)
add_test(NAME groovebox-core-clippy
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} clippy --locked --manifest-path ${GROOVEBOX_CORE_DIR}/Cargo.toml --all-targets -- -D warnings)
set_tests_properties(groovebox-core-tests groovebox-core-clippy PROPERTIES TIMEOUT 1200)

if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    # Dandrum's own CLAP plugins, to host.
    set(GROOVEBOX_CLAP ${CMAKE_CURRENT_BINARY_DIR}/groovebox-clap/DandrumHeadlessProof.clap)
    set(GROOVEBOX_CLAP_TARGET ${CMAKE_CURRENT_BINARY_DIR}/rust-products-groovebox-clap)
    add_custom_target(dandrum-groovebox-clap-fixture
        BYPRODUCTS ${GROOVEBOX_CLAP}
        COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${GROOVEBOX_CLAP_TARGET}
            ${CARGO_BIN} build --release --locked --jobs 2
            --manifest-path ${CMAKE_CURRENT_SOURCE_DIR}/src/clap-adapter/Cargo.toml --lib
        COMMAND ${CMAKE_COMMAND} -E make_directory ${CMAKE_CURRENT_BINARY_DIR}/groovebox-clap
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
            ${GROOVEBOX_CLAP_TARGET}/release/libdandrum_clap_adapter.so ${GROOVEBOX_CLAP}
        WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
        COMMENT "Building Dandrum's CLAP plugins for the groovebox tests")

    add_executable(dandrum-groovebox-test tests/cpp/GrooveboxTest.cpp)
    dandrum_configure_groovebox(dandrum-groovebox-test)
    target_compile_definitions(dandrum-groovebox-test PRIVATE JUCE_MODAL_LOOPS_PERMITTED=1)
    add_dependencies(dandrum-groovebox-test dandrum-groovebox-clap-fixture dandrum-patch-player_VST3)
    get_target_property(GROOVEBOX_VST3 dandrum-patch-player_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
    add_test(NAME groovebox COMMAND dandrum-groovebox-test "${GROOVEBOX_CLAP}" "${GROOVEBOX_VST3}"
        "${CMAKE_CURRENT_BINARY_DIR}/groovebox-evidence")
    add_test(NAME groovebox-clap-host
        COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
            DANDRUM_CLAP_PLUGIN_PATH=${GROOVEBOX_CLAP}
            ${CARGO_BIN} test --locked --manifest-path ${GROOVEBOX_CORE_DIR}/Cargo.toml
            --test dandrum_plugins -- --ignored)
    set_tests_properties(groovebox groovebox-clap-host PROPERTIES TIMEOUT 1200)
endif()
