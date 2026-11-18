FROM node:22-bookworm-slim
WORKDIR /src
COPY packages/ui packages/ui
WORKDIR /src/packages/ui
RUN npm install && npm run build
WORKDIR /src/apps/web
COPY apps/web/package.json apps/web/package-lock.json ./
RUN sed -i 's/\r$//' package-lock.json package.json && npm ci
COPY apps/web ./
EXPOSE 5173
CMD ["npm", "run", "dev", "--", "--host", "0.0.0.0", "--port", "5173"]
