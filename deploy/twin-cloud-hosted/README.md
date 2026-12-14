# Hosted Twin Cloud — deploy scaffold

Docker Compose bundle for a **single-tenant** Twin Cloud Control Center with persisted snapshot storage.

Full runbook: [docs/hosted-twin-cloud.md](../../docs/hosted-twin-cloud.md) · Product GA: [docs/hosted-twin-cloud-product.md](../../docs/hosted-twin-cloud-product.md)

## Quick start (Docker Compose)

```bash
cd deploy/twin-cloud-hosted
cp .env.example .env
# Fill SPANDA_API_KEY, SPANDA_API_KEY_PEPPER and SPANDA_SESSION_JWT_SECRET
# (each: openssl rand -hex 32); optionally SPANDA_TENANT_ID
docker compose up --build
```

The server binds `0.0.0.0` in the container, so it **refuses to start** unless
`SPANDA_API_KEY_PEPPER` and `SPANDA_SESSION_JWT_SECRET` are set to at least 32 bytes.
Without them, session JWTs would be signed with a public default and could be forged.
All `/v1/twins` reads require a Bearer token for this instance's tenant.

Edge clients:

```bash
export SPANDA_TWIN_CLOUD_URL=http://localhost:8080
export SPANDA_TWIN_CLOUD_API_KEY="$SPANDA_API_KEY"
spanda twin cloud push examples/showcase/mission_twin/patrol.sd
spanda twin cloud list
```

## Multi-tenant production

Run **one compose stack per tenant** (different `SPANDA_TENANT_ID`, API key, and volume), or operate a shared Control Center with per-key `tenant_id` scoping — see the hosted runbook.

## Kubernetes

```bash
# Build image (from repo root)
docker build -f deploy/twin-cloud-hosted/Dockerfile -t spanda-twin-cloud:latest .

# Raw manifests
kubectl apply -f deploy/twin-cloud-hosted/k8s/namespace.yaml
kubectl apply -f deploy/twin-cloud-hosted/k8s/configmap.yaml
kubectl apply -f deploy/twin-cloud-hosted/k8s/secret.example.yaml  # edit first
kubectl apply -f deploy/twin-cloud-hosted/k8s/pvc.yaml
kubectl apply -f deploy/twin-cloud-hosted/k8s/deployment.yaml
kubectl apply -f deploy/twin-cloud-hosted/k8s/service.yaml
```

## Helm

```bash
helm upgrade --install twin-cloud deploy/twin-cloud-hosted/helm/twin-cloud \
  --set apiKey="$SPANDA_API_KEY" \
  --set apiKeyPepper="$(openssl rand -hex 32)" \
  --set sessionJwtSecret="$(openssl rand -hex 32)" \
  --set tenantId=default
```

## Verify

```bash
./scripts/hosted_twin_cloud_smoke.sh
```
