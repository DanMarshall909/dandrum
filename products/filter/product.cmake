# The stereo filter effect of spikes/filter-ui, rebuilt as a product from the same patch.
dandrum_add_product(NAME filter KIND effect
    TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml)
dandrum_add_product_host_test(NAME filter)
