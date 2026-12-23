import CompanionCore
import SwiftUI

struct FiltersPopoverView: View {
    @ObservedObject var model: AppModel

    private var pinnedTag: Binding<Int> {
        Binding(
            get: {
                switch model.filterPinned {
                case nil: return 0
                case .some(true): return 1
                case .some(false): return 2
                }
            },
            set: { value in
                switch value {
                case 1: model.filterPinned = true
                case 2: model.filterPinned = false
                default: model.filterPinned = nil
                }
                model.refreshItems()
            }
        )
    }

    private var categoryTag: Binding<Int64> {
        Binding(
            get: { model.filterCategoryId ?? 0 },
            set: { value in
                model.filterCategoryId = value == 0 ? nil : value
                model.filterSubcategoryId = nil
                model.refreshItems()
            }
        )
    }

    private var subcategoryTag: Binding<Int64> {
        Binding(
            get: { model.filterSubcategoryId ?? 0 },
            set: { value in
                model.filterSubcategoryId = value == 0 ? nil : value
                model.refreshItems()
            }
        )
    }

    private var selectedCategoryChildren: [Subcategory] {
        guard let catId = model.filterCategoryId else { return [] }
        return model.filtersMetadata.categories.first(where: { $0.id == catId })?.children ?? []
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Filters")
                .font(.headline)

            Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 10) {
                GridRow {
                    Text("Kind")
                        .foregroundStyle(.secondary)
                    Picker("Kind", selection: $model.filterKind) {
                        Text("All types").tag("")
                        Text("Text").tag("text")
                        Text("Links").tag("link")
                    }
                    .labelsHidden()
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                GridRow {
                    Text("Date")
                        .foregroundStyle(.secondary)
                    Picker("Date", selection: $model.filterDatePreset) {
                        ForEach(DateFilterPreset.allCases) { preset in
                            Text(preset.displayName).tag(preset)
                        }
                    }
                    .labelsHidden()
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                if model.filterDatePreset == .custom {
                    GridRow {
                        Text("From")
                            .foregroundStyle(.secondary)
                        DatePicker("From", selection: $model.customDateFrom, displayedComponents: .date)
                            .labelsHidden()
                    }
                    GridRow {
                        Text("To")
                            .foregroundStyle(.secondary)
                        DatePicker("To", selection: $model.customDateTo, displayedComponents: .date)
                            .labelsHidden()
                    }
                }

                GridRow {
                    Text("Source")
                        .foregroundStyle(.secondary)
                    Picker("Source", selection: $model.filterSource) {
                        Text("All apps").tag("")
                        ForEach(model.filtersMetadata.sources, id: \.self) { src in
                            Text(src).tag(src)
                        }
                    }
                    .labelsHidden()
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                GridRow {
                    Text("Pinned")
                        .foregroundStyle(.secondary)
                    Picker("Pinned", selection: pinnedTag) {
                        Text("All items").tag(0)
                        Text("Pinned only").tag(1)
                        Text("Unpinned only").tag(2)
                    }
                    .labelsHidden()
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                if model.filtersMetadata.classificationEnabled {
                    GridRow {
                        Text("Category")
                            .foregroundStyle(.secondary)
                        Picker("Category", selection: categoryTag) {
                            Text("All categories").tag(Int64(0))
                            ForEach(model.filtersMetadata.categories) { cat in
                                Text(cat.name).tag(cat.id)
                            }
                        }
                        .labelsHidden()
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    if !selectedCategoryChildren.isEmpty {
                        GridRow {
                            Text("Subcategory")
                                .foregroundStyle(.secondary)
                            Picker("Subcategory", selection: subcategoryTag) {
                                Text("All subcategories").tag(Int64(0))
                                ForEach(selectedCategoryChildren) { sub in
                                    Text(sub.name).tag(sub.id)
                                }
                            }
                            .labelsHidden()
                            .frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }

                if model.filtersMetadata.commentsEnabled {
                    GridRow {
                        Text("Comment")
                            .foregroundStyle(.secondary)
                        TextField("Contains text…", text: $model.filterComment)
                            .textFieldStyle(.roundedBorder)
                            .frame(maxWidth: .infinity)
                    }
                }
            }

            Divider()

            HStack {
                if model.activeFilterCount > 0 {
                    Text("\(model.activeFilterCount) active")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button("Clear filters") {
                    model.clearFilters()
                }
                .disabled(model.activeFilterCount == 0 && model.searchQuery.isEmpty)
            }
        }
        .padding(16)
        .frame(width: 310)
        .onChange(of: model.filterKind) { _, _ in model.refreshItems() }
        .onChange(of: model.filterDatePreset) { _, _ in model.refreshItems() }
        .onChange(of: model.customDateFrom) { _, _ in
            if model.filterDatePreset == .custom { model.refreshItems() }
        }
        .onChange(of: model.customDateTo) { _, _ in
            if model.filterDatePreset == .custom { model.refreshItems() }
        }
        .onChange(of: model.filterSource) { _, _ in model.refreshItems() }
        .onChange(of: model.filterComment) { _, _ in model.scheduleSearchRefresh() }
    }
}
