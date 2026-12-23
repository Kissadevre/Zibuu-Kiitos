# Two TigerVNC servers for the VNC integration tests: :1 with the classic VNC
# password (fictitious test value), :2 without authentication.
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends tigervnc-standalone-server tigervnc-tools \
    && rm -rf /var/lib/apt/lists/*
RUN printf 'kiitos-v\n' | vncpasswd -f > /vncpasswd && chmod 600 /vncpasswd
EXPOSE 5901 5902
CMD ["sh", "-c", "Xvnc :1 -rfbport 5901 -localhost=0 -SecurityTypes VncAuth -PasswordFile /vncpasswd -geometry 320x200 & Xvnc :2 -rfbport 5902 -localhost=0 -SecurityTypes None -geometry 320x200 & wait"]
