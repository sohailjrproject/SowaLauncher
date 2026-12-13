import SwiftUI

@main
struct PocketPulseApp: App {
    var body: some Scene { WindowGroup { ContentView() } }
}

struct TaskItem: Identifiable {
    let id = UUID()
    var title: String
    var detail: String
    var done = false
}

struct ContentView: View {
    @State private var tasks: [TaskItem] = [
        .init(title: "Delete old screen recordings", detail: "Settings → General → iPhone Storage → Photos"),
        .init(title: "Offload unused apps", detail: "Keeps your data, frees the app size"),
        .init(title: "Clear Safari website data", detail: "Settings → Safari → Clear History and Website Data"),
        .init(title: "Check battery health", detail: "Settings → Battery → Battery Health & Charging"),
        .init(title: "Turn on Optimized Charging", detail: "Slows battery aging overnight"),
        .init(title: "Empty Recently Deleted photos", detail: "Photos → Albums → Recently Deleted"),
        .init(title: "Remove downloaded videos", detail: "Netflix / YouTube / Disney+ downloads add up fast"),
        .init(title: "Restart your iPhone", detail: "Clears stuck background processes")
    ]
    var progress: Double { Double(tasks.filter(\.done).count) / Double(tasks.count) }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Phone health").font(.headline)
                        ProgressView(value: progress)
                        Text("\(tasks.filter(\.done).count) of \(tasks.count) fixes done")
                            .font(.subheadline).foregroundStyle(.secondary)
                    }.padding(.vertical, 4)
                }
                Section("Fix what's slowing you down") {
                    ForEach($tasks) { $task in
                        Button {
                            task.done.toggle()
                        } label: {
                            HStack(alignment: .top, spacing: 12) {
                                Image(systemName: task.done ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(task.done ? .green : .secondary)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(task.title).strikethrough(task.done)
                                    Text(task.detail).font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }.buttonStyle(.plain)
                    }
                }
            }
            .navigationTitle("Pocket Pulse")
        }
    }
}
