import SwiftUI

@main
struct SowaApp: App {
    @StateObject private var store = Store()
    var body: some Scene {
        WindowGroup {
            RootView().environmentObject(store)
        }
    }
}

struct RootView: View {
    @EnvironmentObject var store: Store
    var body: some View {
        if store.session == nil {
            LoginView()
        } else {
            HomeView()
        }
    }
}

/// Original Sowa logo: pistachio rounded square + near-black S (drawn, no assets).
struct LogoView: View {
    var size: CGFloat = 40
    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: size * 0.26)
                .fill(Color(red: 0.86, green: 0.96, blue: 0.79))
            Text("S")
                .font(.system(size: size * 0.62, weight: .bold))
                .foregroundStyle(Color(red: 0.06, green: 0.08, blue: 0.05))
                .offset(y: size * 0.06)
        }
        .frame(width: size, height: size)
    }
}

struct LoginView: View {
    @EnvironmentObject var store: Store
    @State private var username = ""
    @State private var password = ""
    @State private var signup = false
    var body: some View {
        VStack(spacing: 16) {
            LogoView(size: 88)
            Text("SOWA").font(.system(size: 44, weight: .bold))
            Text("Log in to play with friends").foregroundStyle(.secondary)
            TextField("Username", text: $username)
                .textFieldStyle(.roundedBorder)
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
            SecureField("Password", text: $password)
                .textFieldStyle(.roundedBorder)
            if !store.error.isEmpty {
                Text(store.error).foregroundStyle(.red).font(.footnote)
            }
            Button(signup ? "Sign up" : "Log in") {
                Task { await store.login(username: username, password: password, signup: signup) }
            }
            .buttonStyle(.borderedProminent)
            .frame(maxWidth: .infinity)
            .disabled(store.busy || username.isEmpty || password.isEmpty)
            Button(signup ? "Already have an account? Log in" : "New to Sowa? Sign up") {
                signup.toggle()
            }
            .font(.footnote)
        }
        .padding(28)
        .frame(maxWidth: 420)
    }
}
