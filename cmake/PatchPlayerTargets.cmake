juce_add_binary_data(dandrum-patch-player-starters
    NAMESPACE PatchPlayerStarters
    HEADER_NAME PatchPlayerStarters.h
    SOURCES
        ${CMAKE_CURRENT_SOURCE_DIR}/src/patch-player/starters/starter-synth.yaml
        ${CMAKE_CURRENT_SOURCE_DIR}/src/patch-player/starters/starter-effect.yaml)
set_target_properties(dandrum-patch-player-starters PROPERTIES POSITION_INDEPENDENT_CODE ON)

set(PATCH_PLAYER_SOURCES
    src/patch-player/LivePatch.cpp
    src/patch-player/PatchBindings.cpp
    src/patch-player/PatchPlayerEditor.cpp
    src/patch-player/PatchPlayerProcessor.cpp
    src/patch-player/ProductScreen.cpp
    src/juce-plugin/InstrumentFileWatcher.cpp)

# With the option BROWSER the target shows web pages, as a product with a page does in a build that has a web view.
function(dandrum_configure_patch_player target)
    cmake_parse_arguments(PLAYER "BROWSER" "" "" ${ARGN})
    target_sources(${target} PRIVATE ${PATCH_PLAYER_SOURCES})
    target_include_directories(${target} PRIVATE src/patch-player src/juce-plugin src/juce-wrapper src/juce-web
        src/juce-web/generated)
    target_compile_definitions(${target} PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=$<BOOL:${PLAYER_BROWSER}>)
    target_link_libraries(${target}
        PRIVATE dandrum_engine dandrum-patch-player-starters juce::juce_audio_utils
        PUBLIC juce::juce_recommended_config_flags juce::juce_recommended_warning_flags)
endfunction()

foreach(target dandrum-patch-player dandrum-patch-player-fx)
    dandrum_configure_patch_player(${target})
    target_sources(${target} PRIVATE src/patch-player/PluginEntry.cpp)
endforeach()

add_executable(dandrum-patch-player-test tests/cpp/PatchPlayerTest.cpp)
dandrum_configure_patch_player(dandrum-patch-player-test)
target_compile_definitions(dandrum-patch-player-test PRIVATE DANDRUM_SOURCE_ROOT="${CMAKE_CURRENT_SOURCE_DIR}"
    JUCE_MODAL_LOOPS_PERMITTED=1)
add_test(NAME patch-player COMMAND dandrum-patch-player-test)
set_tests_properties(patch-player PROPERTIES TIMEOUT 120)

# The calls every product's screen has, answered for the starter instrument's patch.
add_executable(dandrum-product-screen-test tests/cpp/ProductScreenTest.cpp)
dandrum_configure_patch_player(dandrum-product-screen-test)
target_compile_definitions(dandrum-product-screen-test PRIVATE DANDRUM_SOURCE_ROOT="${CMAKE_CURRENT_SOURCE_DIR}")
add_test(NAME product-screen COMMAND dandrum-product-screen-test)
set_tests_properties(product-screen PROPERTIES TIMEOUT 120)

# The embedded files of a page, answered by the path a web view asks for.
add_executable(dandrum-embedded-page-test tests/cpp/EmbeddedPageTest.cpp)
target_include_directories(dandrum-embedded-page-test PRIVATE src/juce-web)
target_compile_definitions(dandrum-embedded-page-test PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0)
target_link_libraries(dandrum-embedded-page-test
    PRIVATE juce::juce_core
    PUBLIC juce::juce_recommended_config_flags juce::juce_recommended_warning_flags)
add_test(NAME embedded-page COMMAND dandrum-embedded-page-test)
set_tests_properties(embedded-page PROPERTIES TIMEOUT 60)

add_executable(dandrum-patch-player-host-test tests/cpp/PatchPlayerHostTest.cpp)
target_compile_definitions(dandrum-patch-player-host-test PRIVATE
    JUCE_PLUGINHOST_VST3=1 JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0)
target_link_libraries(dandrum-patch-player-host-test PRIVATE juce::juce_audio_utils)
foreach(target dandrum-patch-player dandrum-patch-player-fx)
    add_dependencies(dandrum-patch-player-host-test ${target}_VST3)
    get_target_property(bundle ${target}_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
    add_test(NAME ${target}-vst3 COMMAND dandrum-patch-player-host-test "${bundle}")
    set_tests_properties(${target}-vst3 PROPERTIES TIMEOUT 120)
endforeach()
