# Minimal OpenSSH server for Kiitos integration tests.
FROM alpine:3.21
RUN apk add --no-cache openssh bash \
 && ssh-keygen -A \
 && adduser -D -s /bin/bash kiitos \
 && echo 'kiitos:kiitos-pass' | chpasswd \
 && sed -i -e 's/^#\?PasswordAuthentication.*/PasswordAuthentication yes/' \
           -e 's/^#\?AllowTcpForwarding.*/AllowTcpForwarding yes/' \
           -e 's/^#\?GatewayPorts.*/GatewayPorts no/' \
           -e 's/^#\?AllowAgentForwarding.*/AllowAgentForwarding yes/' \
           -e 's/^#\?PermitTunnel.*/PermitTunnel no/' -e '/^Subsystem/d' /etc/ssh/sshd_config \
 && echo 'Subsystem sftp internal-sftp' >> /etc/ssh/sshd_config
EXPOSE 22
CMD ["/usr/sbin/sshd", "-D", "-e"]
