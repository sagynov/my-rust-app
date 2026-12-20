import "./style.css";
import Alpine from "alpinejs";

const API = "/api";

// Достаём id пользователя из JWT (на случай, если сервер кладёт его в payload)
function userIdFromToken(token) {
  try {
    const payload = token.split(".")[1].replace(/-/g, "+").replace(/_/g, "/");
    const p = JSON.parse(atob(payload));
    const id = Number(p.user_id ?? p.id ?? p.sub ?? p.uid);
    return Number.isFinite(id) ? id : null;
  } catch {
    return null;
  }
}

Alpine.data("app", () => ({
  // состояние авторизации
  token: localStorage.getItem("token"),
  name: localStorage.getItem("name"),
  userId: Number(localStorage.getItem("userId")) || null,
  mode: "login",
  form: { name: "", password: "" },

  // состояние задач
  todos: [],
  onlyMine: false,
  newTitle: "",
  editingId: null,
  editTitle: "",

  loading: false,
  error: "",

  init() {
    this.load();
  },

  get loggedIn() {
    return !!this.token;
  },

  isMine(todo) {
    return this.loggedIn && todo.user_id === this.userId;
  },

  // Универсальный запрос
  async request(path, { method = "GET", body } = {}) {
    const headers = {};
    if (body) headers["Content-Type"] = "application/json";
    if (this.token) headers["Authorization"] = `Bearer ${this.token}`;

    const res = await fetch(API + path, {
      method,
      headers,
      body: body ? JSON.stringify(body) : undefined,
    });

    const text = await res.text();
    let data = null;
    try {
      data = text ? JSON.parse(text) : null;
    } catch {
      data = text;
    }

    if (!res.ok) {
      if (res.status === 401 && this.token) this.logout();
      const msg =
        (data && (data.error || data.message)) || `Ошибка ${res.status}`;
      throw new Error(msg);
    }
    return data;
  },

  // Обёртка: показывает ошибку, не роняя приложение
  async safe(fn) {
    this.error = "";
    this.loading = true;
    try {
      await fn();
    } catch (e) {
      this.error = e.message;
    } finally {
      this.loading = false;
    }
  },

  // --- Авторизация ---
  submitAuth() {
    return this.safe(async () => {
      const { name, password } = this.form;
      if (!name || !password) throw new Error("Введите имя и пароль");

      if (this.mode === "register") {
        const user = await this.request("/register", {
          method: "POST",
          body: { name, password },
        });
        this.userId = user.id;
      }

      const { token } = await this.request("/login", {
        method: "POST",
        body: { name, password },
      });
      this.token = token;
      this.name = name;
      this.userId = userIdFromToken(token) ?? this.userId;

      localStorage.setItem("token", token);
      localStorage.setItem("name", name);
      if (this.userId) localStorage.setItem("userId", this.userId);

      this.form = { name: "", password: "" };
      await this.fetchTodos();
    });
  },

  logout() {
    this.token = null;
    this.name = null;
    this.userId = null;
    this.onlyMine = false;
    localStorage.removeItem("token");
    localStorage.removeItem("name");
    localStorage.removeItem("userId");
    this.load();
  },

  // --- Задачи ---
  async fetchTodos() {
    const query = this.onlyMine && this.userId ? `?user_id=${this.userId}` : "";
    this.todos = (await this.request("/todos" + query)) || [];
  },

  load() {
    return this.safe(() => this.fetchTodos());
  },

  addTodo() {
    const title = this.newTitle.trim();
    if (!title) return;
    return this.safe(async () => {
      const todo = await this.request("/todos", {
        method: "POST",
        body: { title },
      });
      // если id пользователя не удалось достать из токена, берём из ответа
      if (!this.userId) {
        this.userId = todo.user_id;
        localStorage.setItem("userId", this.userId);
      }
      this.todos.unshift(todo);
      this.newTitle = "";
    });
  },

  toggle(todo) {
    return this.safe(async () => {
      const updated = await this.request(`/todos/${todo.id}`, {
        method: "PUT",
        body: { done: !todo.done },
      });
      Object.assign(todo, updated?.id ? updated : { done: !todo.done });
    });
  },

  startEdit(todo) {
    this.editingId = todo.id;
    this.editTitle = todo.title;
  },

  saveEdit(todo) {
    if (this.editingId !== todo.id) return;
    const title = this.editTitle.trim();
    this.editingId = null;
    if (!title || title === todo.title) return;
    return this.safe(async () => {
      const updated = await this.request(`/todos/${todo.id}`, {
        method: "PUT",
        body: { title },
      });
      Object.assign(todo, updated?.id ? updated : { title });
    });
  },

  remove(todo) {
    return this.safe(async () => {
      await this.request(`/todos/${todo.id}`, { method: "DELETE" });
      this.todos = this.todos.filter((t) => t.id !== todo.id);
    });
  },
}));

window.Alpine = Alpine;
Alpine.start();
