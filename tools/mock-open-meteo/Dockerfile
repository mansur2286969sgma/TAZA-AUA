FROM python:3.12-alpine
WORKDIR /app
COPY server.py .
EXPOSE 8090
HEALTHCHECK --interval=5s --timeout=2s --retries=10 CMD wget -qO- http://localhost:8090/health || exit 1
CMD ["python", "-u", "server.py"]
