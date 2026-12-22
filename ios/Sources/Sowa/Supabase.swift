import Foundation

/// Same Supabase backend as the desktop apps (publishable key is public,
/// row-level security protects the data).
enum Backend {
    static let url = "https://axtcihirwcogyeffclfr.supabase.co"
    static let key = "sb_publishable_p2iEXeEdO39wGcsN_NPjOA_QUstNTFO"
}

struct Session: Codable {
    var accessToken: String
    var refreshToken: String
    var userId: String
    var username: String
}

struct OnlineGame: Identifiable, Decodable {
    var id: String
    var name: String
    var description: String?
    var plays: Int
    var placeJson: String?
    enum CodingKeys: String, CodingKey {
        case id, name, description, plays
        case placeJson = "place_json"
    }
}

struct FriendRow: Identifiable {
    var id: String
    var username: String
    var status: String // online / in_game / offline
    var gameName: String?
    var serverAddress: String?
}

struct LiveServer: Identifiable, Decodable {
    var id: String
    var address: String
    var playerCount: Int
    var maxPlayers: Int
    enum CodingKeys: String, CodingKey {
        case id, address
        case playerCount = "player_count"
        case maxPlayers = "max_players"
    }
}

@MainActor
final class Store: ObservableObject {
    @Published var session: Session?
    @Published var games: [OnlineGame] = []
    @Published var friends: [FriendRow] = []
    @Published var servers: [LiveServer] = []
    @Published var error: String = ""
    @Published var busy = false

    init() {
        if let data = UserDefaults.standard.data(forKey: "sowa-session"),
           let s = try? JSONDecoder().decode(Session.self, from: data) {
            session = s
        }
    }

    private func request(_ path: String, method: String = "GET", body: [String: Any]? = nil, auth: Bool = true) async throws -> Data {
        var req = URLRequest(url: URL(string: Backend.url + path)!)
        req.httpMethod = method
        req.setValue(Backend.key, forHTTPHeaderField: "apikey")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if auth, let s = session {
            req.setValue("Bearer \(s.accessToken)", forHTTPHeaderField: "Authorization")
        }
        if let body {
            req.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        let (data, resp) = try await URLSession.shared.data(for: req)
        let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
        if code >= 400 {
            let msg = (try? JSONSerialization.jsonObject(with: data) as? [String: Any])
            throw NSError(domain: "sowa", code: code, userInfo: [
                NSLocalizedDescriptionKey: (msg?["msg"] as? String)
                    ?? (msg?["message"] as? String) ?? "Request failed (\(code))"
            ])
        }
        return data
    }

    func login(username: String, password: String, signup: Bool) async {
        busy = true; error = ""
        defer { busy = false }
        let email = "\(username.lowercased())@sowa.local"
        do {
            let path = signup ? "/auth/v1/signup" : "/auth/v1/token?grant_type=password"
            var body: [String: Any] = ["email": email, "password": password]
            if signup { body["data"] = ["username": username] }
            let data = try await request(path, method: "POST", body: body, auth: false)
            let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any] ?? [:]
            guard let access = obj["access_token"] as? String,
                  let refresh = obj["refresh_token"] as? String,
                  let user = obj["user"] as? [String: Any],
                  let uid = user["id"] as? String else {
                error = "Confirm email is ON in Supabase - turn it off, then try again."
                return
            }
            let s = Session(accessToken: access, refreshToken: refresh, userId: uid, username: username)
            session = s
            UserDefaults.standard.set(try? JSONEncoder().encode(s), forKey: "sowa-session")
            await refreshAll()
        } catch {
            self.error = error.localizedDescription
        }
    }

    func logout() {
        session = nil
        UserDefaults.standard.removeObject(forKey: "sowa-session")
    }

    func refreshAll() async {
        await fetchGames()
        await fetchServers()
        await fetchFriends()
    }

    func fetchGames() async {
        if let data = try? await request("/rest/v1/games?select=id,name,description,plays&order=plays.desc&limit=50"),
           let list = try? JSONDecoder().decode([OnlineGame].self, from: data) {
            games = list
        }
    }

    func fetchServers() async {
        if let data = try? await request("/rest/v1/servers_live?select=id,address,player_count,max_players"),
           let list = try? JSONDecoder().decode([LiveServer].self, from: data) {
            servers = list
        }
    }

    func fetchFriends() async {
        guard let me = session?.userId else { return }
        guard let data = try? await request(
            "/rest/v1/friendships?or=(requester.eq.\(me),addressee.eq.\(me))&status=eq.accepted&select=requester,addressee"),
            let rows = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]] else { return }
        let ids = rows.compactMap { r -> String? in
            let a = r["requester"] as? String, b = r["addressee"] as? String
            return a == me ? b : a
        }
        guard !ids.isEmpty else { friends = []; return }
        let list = ids.joined(separator: ",")
        var names: [String: String] = [:]
        if let d = try? await request("/rest/v1/profiles?id=in.(\(list))&select=id,username"),
           let profs = try? JSONSerialization.jsonObject(with: d) as? [[String: Any]] {
            for p in profs {
                if let id = p["id"] as? String, let n = p["username"] as? String { names[id] = n }
            }
        }
        var presence: [String: [String: Any]] = [:]
        if let d = try? await request("/rest/v1/presence?user_id=in.(\(list))&select=user_id,status,game_name,server_address,updated_at"),
           let rows2 = try? JSONSerialization.jsonObject(with: d) as? [[String: Any]] {
            for r in rows2 {
                if let id = r["user_id"] as? String { presence[id] = r }
            }
        }
        friends = ids.map { id in
            let p = presence[id]
            return FriendRow(
                id: id,
                username: names[id] ?? "Player",
                status: (p?["status"] as? String) ?? "offline",
                gameName: p?["game_name"] as? String,
                serverAddress: p?["server_address"] as? String)
        }
    }

    func downloadPlace(gameId: String) async -> String? {
        guard let data = try? await request("/rest/v1/games?id=eq.\(gameId)&select=id,name,description,plays,place_json"),
              let list = try? JSONDecoder().decode([OnlineGame].self, from: data) else { return nil }
        _ = try? await request("/rest/v1/rpc/increment_game_plays", method: "POST", body: ["game_id": gameId])
        return list.first?.placeJson
    }
}
