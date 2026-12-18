export function ErrorState({ title, message }: { title: string; message: string }) {
  return (
    <div className="card mx-auto mt-10 max-w-xl p-8 text-center">
      <div className="mb-3 text-4xl">🌫️</div>
      <h1 className="text-lg font-semibold text-white">{title}</h1>
      <p className="mt-2 text-sm text-muted">{message}</p>
    </div>
  );
}
