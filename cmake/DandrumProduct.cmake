# Turns a short declaration into a plugin of its own. A product is a patch and a
# title: the processor, the editor, the plugin formats and the state saved with a
# host's project are the Patch Player's (cmake/PatchPlayerTargets.cmake).
#
#   dandrum_add_product(NAME filter KIND effect
#       TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml)
#
# NAME         lower-case words joined by hyphens; the folder under products/
# KIND         instrument or effect
# TITLE        the name a host shows
# PLUGIN_CODE  four characters, the first upper case, unlike every other plugin's
# PATCH        the patch file, relative to the product's folder
set(DANDRUM_PRODUCT_TARGET_PREFIX dandrum-product-)
set(DANDRUM_PRODUCT_KINDS instrument effect)
set(DANDRUM_PRODUCT_ENTRY ${CMAKE_CURRENT_LIST_DIR}/../src/patch-player/ProductEntry.cpp)
set(DANDRUM_PRODUCT_PATCH_FILE patch.yaml) # ProductEntry.cpp reads the symbol JUCE makes of this name
# Every plugin code the build files give a plugin by name; products add theirs.
file(GLOB dandrum_build_files ${CMAKE_CURRENT_LIST_DIR}/../CMakeLists.txt ${CMAKE_CURRENT_LIST_DIR}/*.cmake)
list(REMOVE_ITEM dandrum_build_files ${CMAKE_CURRENT_LIST_FILE}) # this file names codes only as examples
set(dandrum_declared_codes)
foreach(build_file ${dandrum_build_files})
    file(READ ${build_file} build_text)
    string(REGEX MATCHALL "PLUGIN_CODE[ \t\r\n]+[A-Za-z0-9]+" codes "${build_text}")
    list(TRANSFORM codes REPLACE "PLUGIN_CODE[ \t\r\n]+" "")
    list(APPEND dandrum_declared_codes ${codes})
endforeach()
set_property(GLOBAL PROPERTY DANDRUM_PRODUCT_CODES ${dandrum_declared_codes})

function(dandrum_add_product)
    cmake_parse_arguments(PRODUCT "" "NAME;KIND;TITLE;PLUGIN_CODE;PATCH" "" ${ARGN})
    foreach(argument NAME KIND TITLE PLUGIN_CODE PATCH)
        if(NOT PRODUCT_${argument})
            message(FATAL_ERROR "dandrum_add_product: ${argument} is required")
        endif()
    endforeach()
    if(PRODUCT_UNPARSED_ARGUMENTS)
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): unknown arguments ${PRODUCT_UNPARSED_ARGUMENTS}")
    endif()
    if(NOT PRODUCT_NAME MATCHES "^[a-z][a-z0-9]*(-[a-z0-9]+)*$")
        message(FATAL_ERROR
            "dandrum_add_product: NAME '${PRODUCT_NAME}' must be lower-case words joined by hyphens, such as bright-keys")
    endif()
    if(NOT PRODUCT_KIND IN_LIST DANDRUM_PRODUCT_KINDS)
        message(FATAL_ERROR
            "dandrum_add_product(${PRODUCT_NAME}): KIND '${PRODUCT_KIND}' must be one of: ${DANDRUM_PRODUCT_KINDS}")
    endif()
    if(NOT PRODUCT_PLUGIN_CODE MATCHES "^[A-Z][A-Za-z0-9][A-Za-z0-9][A-Za-z0-9]$")
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): PLUGIN_CODE '${PRODUCT_PLUGIN_CODE}' must be four "
            "letters or digits starting with an upper-case letter, such as Dflt")
    endif()
    get_property(codes GLOBAL PROPERTY DANDRUM_PRODUCT_CODES)
    if(PRODUCT_PLUGIN_CODE IN_LIST codes)
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): PLUGIN_CODE '${PRODUCT_PLUGIN_CODE}' is already "
            "used by another plugin; a host would confuse the two. Choose another.")
    endif()
    set_property(GLOBAL APPEND PROPERTY DANDRUM_PRODUCT_CODES ${PRODUCT_PLUGIN_CODE})
    get_filename_component(patch "${PRODUCT_PATCH}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_LIST_DIR}")
    if(NOT EXISTS "${patch}")
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): PATCH ${patch} does not exist")
    endif()

    set(target ${DANDRUM_PRODUCT_TARGET_PREFIX}${PRODUCT_NAME})
    if(PRODUCT_KIND STREQUAL "instrument")
        set(is_synth TRUE)
    else()
        set(is_synth FALSE)
    endif()
    juce_add_plugin(${target}
        COMPANY_NAME Dandrum
        PLUGIN_MANUFACTURER_CODE Dndr
        PLUGIN_CODE ${PRODUCT_PLUGIN_CODE}
        FORMATS AU VST3 Standalone
        IS_SYNTH ${is_synth}
        NEEDS_MIDI_INPUT TRUE
        NEEDS_MIDI_OUTPUT TRUE
        PRODUCT_NAME "${PRODUCT_TITLE}")
    # One header name and one symbol for every product, each in its own library,
    # so that the entry point is the same source for all of them. JUCE names the
    # symbol after the file, so the patch is embedded under one name whatever its own.
    set(embedded "${CMAKE_CURRENT_BINARY_DIR}/products/${PRODUCT_NAME}/${DANDRUM_PRODUCT_PATCH_FILE}")
    configure_file("${patch}" "${embedded}" COPYONLY)
    juce_add_binary_data(${target}-patch
        NAMESPACE DandrumProductPatch
        HEADER_NAME DandrumProductPatch.h
        SOURCES "${embedded}")
    set_target_properties(${target}-patch PROPERTIES POSITION_INDEPENDENT_CODE ON)
    dandrum_configure_patch_player(${target})
    target_sources(${target} PRIVATE ${DANDRUM_PRODUCT_ENTRY})
    target_link_libraries(${target} PRIVATE ${target}-patch)
    set_property(GLOBAL PROPERTY DANDRUM_PRODUCT_TITLE_${PRODUCT_NAME} "${PRODUCT_TITLE}")
    set_property(GLOBAL APPEND PROPERTY DANDRUM_PRODUCT_TARGETS ${target})
endfunction()
