import SwiftUI

/// Light Home matching the desktop layout: slim icon rail, pill search,
/// friends circles, Continue + Recommended square-card grids.
struct HomeView: View {
    @EnvironmentObject var store: Store
    @State private var search = ""
    @State private var selected: OnlineGame?
    @State private var tab = 0 // 0 home 1 discover 2 servers 3 friends

    private var shown: [OnlineGame] {
        store.games.filter { search.isEmpty || $0.name.localizedCaseInsensitiveContains(search) }
    }

    var body: some View {
        HStack(spacing: 0) {
            // slim icon rail
            VStack(spacing: 18) {
                LogoView(size: 36)
                railIcon("house.fill", 0)
                railIcon("safari", 1)
                railIcon("server.rack", 2)
                railIcon("person.2.fill", 3)
                Spacer()
                Button { store.logout() } label: {
                    Image(systemName: "gearshape").foregroundStyle(.secondary)
                }
            }
            .padding(.vertical, 14)
            .frame(width: 56)
            .background(Color.white)
            Divider()

            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    HStack {
                        Text(tab == 2 ? "Servers" : "Home")
                            .font(.system(size: 28, weight: .bold))
                        Spacer()
                        HStack {
                            Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                            TextField("Search", text: $search).autocorrectionDisabled()
                        }
                        .padding(.horizontal, 14).padding(.vertical, 9)
                        .background(Color(red: 0.93, green: 0.94, blue: 0.95))
                        .clipShape(Capsule())
                        .frame(maxWidth: 400)
                        Spacer()
                        Image(systemName: "bell").foregroundStyle(.secondary)
                        LogoView(size: 36)
                    }

                    if tab == 2 {
                        serversSection
                    } else {
                        friendsSection
                        sectionHeader("Continue")
                        cardRow(Array(shown.prefix(6)))
                        sectionHeader("Recommended For You")
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 128), spacing: 14)], spacing: 18) {
                            ForEach(shown) { game in card(game) }
                            card(OnlineGame(id: "demo", name: "Sky Hop Demo",
                                            description: "Hop the steps, bounce high, reach the flag!",
                                            plays: 0, placeJson: nil))
                        }
                        if shown.isEmpty {
                            Text("Online games published from Sowa Studios will appear here.")
                                .foregroundStyle(.secondary)
                        }
                    }
                }
                .padding(20)
            }
            .background(Color(red: 0.97, green: 0.98, blue: 0.98))
        }
        .task { await store.refreshAll() }
        .refreshable { await store.refreshAll() }
        .sheet(item: $selected) { game in
            DetailView(game: game)
        }
    }

    private func railIcon(_ name: String, _ id: Int) -> some View {
        Button { tab = id } label: {
            Image(systemName: name)
                .font(.system(size: 20))
                .foregroundStyle(tab == id ? Color(red: 0.42, green: 0.30, blue: 0.94) : .secondary)
                .frame(width: 40, height: 44)
                .background(tab == id ? Color(red: 0.49, green: 0.36, blue: 1.0).opacity(0.14) : .clear)
                .clipShape(RoundedRectangle(cornerRadius: 12))
        }
    }

    private func sectionHeader(_ title: String) -> some View {
        HStack {
            Text(title).font(.system(size: 21, weight: .semibold))
            Spacer()
            Text("See All").font(.footnote).foregroundStyle(.secondary)
                .padding(.horizontal, 12).padding(.vertical, 6)
                .overlay(Capsule().stroke(Color.gray.opacity(0.3)))
        }
    }

    private var friendsSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            sectionHeader("Friends")
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 18) {
                    VStack(spacing: 6) {
                        ZStack {
                            Circle().fill(Color(red: 0.93, green: 0.94, blue: 0.95))
                            Image(systemName: "person.2").foregroundStyle(.secondary)
                        }
                        .frame(width: 68, height: 68)
                        Text("Add Friends").font(.caption).foregroundStyle(.secondary)
                    }
                    ForEach(store.friends) { f in
                        VStack(spacing: 6) {
                            ZStack(alignment: .bottomTrailing) {
                                Circle().fill(Color(red: 0.93, green: 0.94, blue: 0.95))
                                    .frame(width: 68, height: 68)
                                Text(String(f.username.prefix(1)).uppercased())
                                    .font(.system(size: 26, weight: .bold))
                                    .frame(width: 68, height: 68)
                                Circle()
                                    .fill(f.status == "offline" ? Color.gray : Color.green)
                                    .frame(width: 14, height: 14)
                                    .overlay(Circle().stroke(Color.white, lineWidth: 2))
                            }
                            Text(f.username).font(.caption).lineLimit(1)
                            if f.status == "in_game" {
                                Text("Join").font(.caption2).bold()
                                    .padding(.horizontal, 12).padding(.vertical, 4)
                                    .background(Color(red: 0.42, green: 0.30, blue: 0.94))
                                    .foregroundStyle(.white).clipShape(Capsule())
                            }
                        }
                        .frame(width: 76)
                    }
                }
            }
        }
    }

    private var serversSection: some View {
        VStack(alignment: .leading, spacing: 12) {
            if store.servers.isEmpty {
                Text("Live servers will appear here. Host a game on PC and it shows up!")
                    .foregroundStyle(.secondary)
            }
            ForEach(store.servers) { sv in
                HStack {
                    GameArt(name: sv.address).frame(width: 64, height: 64)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                    VStack(alignment: .leading) {
                        Text(sv.address).font(.headline)
                        Text("\(sv.playerCount)/\(sv.maxPlayers) players")
                            .foregroundStyle(.secondary).font(.subheadline)
                    }
                    Spacer()
                }
                .padding(10).background(Color.white)
                .clipShape(RoundedRectangle(cornerRadius: 14))
            }
        }
    }

    private func cardRow(_ games: [OnlineGame]) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .top, spacing: 14) {
                ForEach(games) { game in card(game).frame(width: 140) }
                card(OnlineGame(id: "demo", name: "Sky Hop Demo", description: nil, plays: 0, placeJson: nil))
                    .frame(width: 140)
            }
        }
    }

    private func card(_ game: OnlineGame) -> some View {
        Button { selected = game } label: {
            VStack(alignment: .leading, spacing: 5) {
                GameArt(name: game.name)
                    .aspectRatio(1, contentMode: .fit)
                    .clipShape(RoundedRectangle(cornerRadius: 10))
                Text(game.name)
                    .font(.system(size: 15)).foregroundStyle(.primary)
                    .lineLimit(2).multilineTextAlignment(.leading)
                HStack(spacing: 4) {
                    Image(systemName: "play.fill").font(.system(size: 10))
                    Text("\(game.plays) plays").font(.caption)
                }
                .foregroundStyle(.secondary)
            }
        }
        .buttonStyle(.plain)
    }
}

/// Generated game art (gradient sky, island, tree, flag) - deterministic.
struct GameArt: View {
    var name: String
    var body: some View {
        let hash = name.unicodeScalars.reduce(2166136261 as UInt32) { ($0 ^ $1.value) &* 16777619 }
        let palettes: [(Color, Color)] = [
            (.purple, .pink), (.orange, .yellow), (.blue, .teal),
            (.indigo, .purple), (.teal, .green),
        ]
        let (c1, c2) = palettes[Int(hash % 5)]
        ZStack {
            LinearGradient(colors: [c1, c2], startPoint: .top, endPoint: .bottom)
            GeometryReader { geo in
                let w = geo.size.width, h = geo.size.height
                Circle().fill(Color.yellow.opacity(0.9))
                    .frame(width: h * 0.22).position(x: w * 0.72, y: h * 0.24)
                Path { p in
                    p.move(to: CGPoint(x: w * 0.08, y: h * 0.68))
                    p.addLine(to: CGPoint(x: w * 0.92, y: h * 0.68))
                    p.addLine(to: CGPoint(x: w * 0.5, y: h * 1.02))
                    p.closeSubpath()
                }.fill(Color(red: 0.55, green: 0.38, blue: 0.24))
                Path { p in
                    p.move(to: CGPoint(x: w * 0.08, y: h * 0.68))
                    p.addLine(to: CGPoint(x: w * 0.5, y: h * 0.55))
                    p.addLine(to: CGPoint(x: w * 0.92, y: h * 0.68))
                    p.addLine(to: CGPoint(x: w * 0.5, y: h * 0.78))
                    p.closeSubpath()
                }.fill(Color(red: 0.37, green: 0.78, blue: 0.43))
                RoundedRectangle(cornerRadius: 4)
                    .fill(Color(red: 0.2, green: 0.66, blue: 0.33))
                    .frame(width: h * 0.26, height: h * 0.26)
                    .position(x: w * 0.2, y: h * 0.42)
                Image(systemName: "flag.fill")
                    .foregroundStyle(.orange)
                    .position(x: w * 0.78, y: h * 0.4)
            }
        }
    }
}

struct DetailView: View {
    @EnvironmentObject var store: Store
    var game: OnlineGame
    @State private var playing = false
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                GameArt(name: game.name)
                    .aspectRatio(1, contentMode: .fit)
                    .clipShape(RoundedRectangle(cornerRadius: 14))
                Text(game.name).font(.system(size: 34, weight: .bold))
                HStack {
                    Image(systemName: "play.fill")
                    Text("\(game.plays) plays").foregroundStyle(.secondary)
                }
                Button {
                    playing = true
                } label: {
                    Label("Play", systemImage: "play.fill")
                        .font(.title3.bold()).frame(maxWidth: .infinity)
                        .padding(.vertical, 8)
                }
                .buttonStyle(.borderedProminent)
                .tint(Color(red: 0, green: 0.48, blue: 0.30))
                Text("Description").font(.title3.bold())
                Text(game.description ?? "No description yet.").foregroundStyle(.secondary)
                Text("Servers").font(.title3.bold())
                Text("Press Play to jump in. Multiplayer join from iPhone is coming - host on PC for now.")
                    .foregroundStyle(.secondary)
            }
            .padding(20)
        }
        .fullScreenCover(isPresented: $playing) {
            PlayView(game: game)
        }
    }
}
