import SwiftUI
import SceneKit

/// Touch play mode: SceneKit scene built from the game's place_json
/// (same format as desktop), virtual joystick + jump. Single-player
/// preview for now - multiplayer netcode is not in the iOS app yet.
struct PlayView: View {
    @EnvironmentObject var store: Store
    @Environment(\.dismiss) var dismiss
    var game: OnlineGame
    @StateObject private var engine = Engine()

    var body: some View {
        ZStack(alignment: .bottom) {
            SceneView(scene: engine.scene, pointOfView: engine.cameraNode,
                      options: [.rendersContinuously])
                .ignoresSafeArea()
            HStack(alignment: .bottom) {
                Joystick { dx, dy in engine.move = (dx, dy) }
                    .frame(width: 130, height: 130)
                Spacer()
                Button {
                    engine.jump()
                } label: {
                    Image(systemName: "arrow.up")
                        .font(.title.bold())
                        .frame(width: 76, height: 76)
                        .background(Color.white.opacity(0.85))
                        .clipShape(Circle())
                }
            }
            .padding(24)
            VStack {
                HStack {
                    Button {
                        dismiss()
                    } label: {
                        Label("Menu", systemImage: "line.3.horizontal")
                            .padding(.horizontal, 14).padding(.vertical, 9)
                            .background(Color.white.opacity(0.9))
                            .clipShape(Capsule())
                    }
                    Spacer()
                    Text(game.name).bold()
                        .padding(.horizontal, 14).padding(.vertical, 9)
                        .background(Color.white.opacity(0.9))
                        .clipShape(Capsule())
                }
                Spacer()
            }
            .padding(16)
        }
        .task {
            if game.id != "demo", let json = await store.downloadPlace(gameId: game.id) {
                engine.load(placeJson: json)
            } else {
                engine.loadDemo()
            }
            engine.start()
        }
        .onDisappear { engine.stop() }
    }
}

struct Joystick: View {
    var onChange: (Float, Float) -> Void
    @State private var offset = CGSize.zero
    var body: some View {
        ZStack {
            Circle().fill(Color.white.opacity(0.35))
            Circle().fill(Color.white.opacity(0.9))
                .frame(width: 56, height: 56)
                .offset(offset)
        }
        .gesture(DragGesture()
            .onChanged { v in
                let maxR: CGFloat = 42
                var dx = v.translation.width, dy = v.translation.height
                let len = max(1, sqrt(dx * dx + dy * dy))
                if len > maxR { dx *= maxR / len; dy *= maxR / len }
                offset = CGSize(width: dx, height: dy)
                onChange(Float(dx / maxR), Float(dy / maxR))
            }
            .onEnded { _ in
                offset = .zero
                onChange(0, 0)
            })
    }
}

struct BlockData: Decodable {
    var pos: [Float]
    var size: [Float]
    var color: [Int]
    var kind: String
}
struct PlaceData: Decodable {
    var name: String
    var blocks: [BlockData]
}

@MainActor
final class Engine: ObservableObject {
    let scene = SCNScene()
    let cameraNode = SCNNode()
    private var avatar = SCNNode()
    private var blocks: [BlockData] = []
    private var timer: Timer?
    var move: (Float, Float) = (0, 0)
    private var velY: Float = 0
    private var pos = SCNVector3(0, 3, 4)
    private var yaw: Float = 0

    init() {
        scene.background.contents = UIColor(red: 0.53, green: 0.81, blue: 0.98, alpha: 1)
        let sun = SCNNode()
        sun.light = SCNLight()
        sun.light?.type = .directional
        sun.eulerAngles = SCNVector3(-0.9, 0.6, 0)
        scene.rootNode.addChildNode(sun)
        let amb = SCNNode()
        amb.light = SCNLight()
        amb.light?.type = .ambient
        amb.light?.intensity = 500
        scene.rootNode.addChildNode(amb)
        cameraNode.camera = SCNCamera()
        cameraNode.camera?.zFar = 400
        scene.rootNode.addChildNode(cameraNode)
        // blocky avatar: legs/torso/head
        func box(_ w: CGFloat, _ h: CGFloat, _ d: CGFloat, _ c: UIColor, _ y: Float) {
            let n = SCNNode(geometry: SCNBox(width: w, height: h, length: d, chamferRadius: 0.03))
            n.geometry?.firstMaterial?.diffuse.contents = c
            n.position = SCNVector3(0, y, 0)
            avatar.addChildNode(n)
        }
        box(0.9, 1.0, 0.5, .systemBlue, 0.5)
        box(1.1, 1.1, 0.55, .systemOrange, 1.55)
        box(0.9, 0.95, 0.9, UIColor(red: 0.96, green: 0.80, blue: 0.59, alpha: 1), 2.55)
        scene.rootNode.addChildNode(avatar)
    }

    func loadDemo() {
        // Built-in mini course when no online place is available.
        blocks = [
            BlockData(pos: [0, -0.5, 0], size: [16, 1, 16], color: [94, 199, 110], kind: "Normal"),
            BlockData(pos: [0, 0.5, -11], size: [4, 1, 4], color: [251, 191, 36], kind: "Normal"),
            BlockData(pos: [0, 1.5, -16], size: [4, 1, 4], color: [249, 115, 22], kind: "Normal"),
            BlockData(pos: [0, 2.5, -21], size: [4, 1, 4], color: [236, 72, 153], kind: "Normal"),
            BlockData(pos: [0, 3.5, -27], size: [8, 1, 8], color: [96, 165, 250], kind: "Normal"),
            BlockData(pos: [0, 5.5, -27], size: [2, 4, 2], color: [251, 146, 60], kind: "Goal"),
        ]
        build()
    }

    func load(placeJson: String) {
        if let data = placeJson.data(using: .utf8),
           let place = try? JSONDecoder().decode(PlaceData.self, from: data) {
            blocks = place.blocks
            if let spawn = blocks.first(where: { $0.kind == "Spawn" }) {
                pos = SCNVector3(spawn.pos[0], spawn.pos[1] + 2, spawn.pos[2])
            }
            build()
        } else {
            loadDemo()
        }
    }

    private func build() {
        for b in blocks {
            let geo = SCNBox(width: CGFloat(b.size[0]), height: CGFloat(b.size[1]),
                             length: CGFloat(b.size[2]), chamferRadius: 0.02)
            geo.firstMaterial?.diffuse.contents = UIColor(
                red: CGFloat(b.color[0]) / 255, green: CGFloat(b.color[1]) / 255,
                blue: CGFloat(b.color[2]) / 255, alpha: 1)
            let n = SCNNode(geometry: geo)
            n.position = SCNVector3(b.pos[0], b.pos[1], b.pos[2])
            scene.rootNode.addChildNode(n)
        }
    }

    func jump() {
        if grounded() { velY = 11 }
    }

    private func groundHeight() -> Float {
        var best: Float = -50
        for b in blocks where b.kind != "Coin" {
            let top = b.pos[1] + b.size[1] / 2
            if abs(pos.x - b.pos[0]) < b.size[0] / 2 + 0.3,
               abs(pos.z - b.pos[2]) < b.size[2] / 2 + 0.3,
               top <= pos.y + 0.6, top > best {
                best = top
            }
        }
        return best
    }

    private func grounded() -> Bool { pos.y <= groundHeight() + 0.05 }

    func start() {
        stop()
        timer = Timer.scheduledTimer(withTimeInterval: 1.0 / 60.0, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.tick() }
        }
    }

    func stop() { timer?.invalidate(); timer = nil }

    private func tick() {
        let dt: Float = 1.0 / 60.0
        let speed: Float = 11
        if move.0 != 0 || move.1 != 0 {
            yaw = atan2(move.0, move.1) + .pi
            pos.x += move.0 * speed * dt
            pos.z += move.1 * speed * dt
        }
        velY -= 30 * dt
        pos.y += velY * dt
        let g = groundHeight()
        if pos.y < g { pos.y = g; velY = 0 }
        if pos.y < -30 { pos = SCNVector3(0, 4, 4); velY = 0 }
        avatar.position = pos
        avatar.eulerAngles = SCNVector3(0, yaw, 0)
        cameraNode.position = SCNVector3(pos.x, pos.y + 9, pos.z + 15)
        cameraNode.look(at: SCNVector3(pos.x, pos.y + 1.5, pos.z))
    }
}
