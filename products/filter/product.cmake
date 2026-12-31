# The stereo filter effect of spikes/filter-ui, rebuilt as a product from the same patch.
dandrum_add_product(NAME filter KIND effect
    TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml)

add_executable(dandrum-product-filter-host-test ${CMAKE_CURRENT_LIST_DIR}/tests/HostTest.cpp)
get_property(filter_title GLOBAL PROPERTY DANDRUM_PRODUCT_TITLE_filter)
target_compile_definitions(dandrum-product-filter-host-test PRIVATE
    JUCE_PLUGINHOST_VST3=1 JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0 DANDRUM_PRODUCT_TITLE="${filter_title}")
target_link_libraries(dandrum-product-filter-host-test PRIVATE juce::juce_audio_utils)
add_dependencies(dandrum-product-filter-host-test dandrum-product-filter_VST3 dandrum-patch-player-fx_VST3)
get_target_property(filter_bundle dandrum-product-filter_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
get_target_property(patch_player_fx_bundle dandrum-patch-player-fx_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
add_test(NAME product-filter-vst3
    COMMAND dandrum-product-filter-host-test "${filter_bundle}" "${patch_player_fx_bundle}")
set_tests_properties(product-filter-vst3 PROPERTIES TIMEOUT 120)
