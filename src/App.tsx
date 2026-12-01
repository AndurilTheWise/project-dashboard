import { Board } from "./board/Board";
import { TopBar } from "./components/TopBar";

export default function App() {
  return (
    <div className="app">
      <TopBar projectCount={0} />
      <Board />
    </div>
  );
}
