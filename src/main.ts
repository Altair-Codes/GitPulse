import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import router from "./router";
import { initSubScrollIsolation } from "./utils/scrollIsolation";
import "./styles/main.css";

initSubScrollIsolation();

const app = createApp(App);
app.use(createPinia());
app.use(router);
app.mount("#app");
