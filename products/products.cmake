# Every product in this folder, one name per line. A product is a folder with a
# product.cmake that calls dandrum_add_product; cmake/DandrumProduct.cmake builds it.
# ./scaffold new adds a name before the products:end line, and
# tests/python/test_demo_inventory.py fails when this list and the folders differ.
set(DANDRUM_PRODUCTS
    # products:begin
    filter
    starter-instrument
    starter-effect
    starter-app
    # products:end
)
foreach(product ${DANDRUM_PRODUCTS})
    include(${CMAKE_CURRENT_LIST_DIR}/${product}/product.cmake)
endforeach()
dandrum_add_products_told_apart_test(OTHERS dandrum-patch-player dandrum-patch-player-fx)
dandrum_add_product_screen_calls_test()
dandrum_add_page_builds_current_test(OTHERS web/groovebox)
